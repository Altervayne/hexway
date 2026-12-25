//! The `setup-io` worker: a setup file's reading, planning and writing, the
//! pictures an import stores, unused pictures moved aside and back, and the
//! handover's renames of `config.ini`, all off the UI thread, since the place
//! may be a slow or redirected drive and a large file takes a moment to plan. It is started for the jobs at
//! hand and dropped once every outcome is taken, so no thread waits while
//! nothing is being exported, imported or handed over.

// -- Std Imports --
use std::path::PathBuf;
use std::time::SystemTime;

// -- Crate Imports --
use super::super::AppState;
use super::handover_files::{HandoverMove, rename_aside};
use crate::app::request_worker::{
    OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes,
};
use crate::app::windows::app_lookup::AppLookup;
use crate::app::windows::pin_target::program_pin;
use crate::config::{
    BUNDLE_CAP, BundleSaveFailed, HeldChord, ImageRestore, ImageSweep, ImportContext, ImportMode, KeepingRename,
    ImportPlan, ImportRefusal, PICTURE_CAP, SettingsStore, SystemIdSource, image_record,
    import_bundle, remove_unused_images, restore_images, save_bundle, store_image,
};
use crate::platform::{InstalledApp, MoveRefused, SystemEvent, rename_keeping_others, rename_never_replacing};

/// A setup file to plan an import from, and what it is planned against.
pub(in crate::app) struct ImportJob {
    pub(in crate::app) path: PathBuf,
    pub(in crate::app) store: SettingsStore,
    pub(in crate::app) held_ids: Vec<String>,
    pub(in crate::app) chords: Vec<HeldChord>,
    /// The installed apps, none while their list is not complete.
    pub(in crate::app) apps: Option<Vec<InstalledApp>>,
    pub(in crate::app) mode: ImportMode,
    /// The settings generation the plan is made against: any commit or
    /// reload since makes it stale.
    pub(in crate::app) generation: u64,
}

/// One job.
pub(in crate::app) enum SetupIoJob {
    /// Write a setup file with its pictures, never inside `own_folders`.
    Export {
        path: PathBuf,
        text: String,
        /// Each picture's file name in the bundle and where it is read from.
        images: Vec<(String, PathBuf)>,
        own_folders: Vec<PathBuf>,
    },
    Plan(Box<ImportJob>),
    /// Store an import's pictures in `folder`, each by the name its records
    /// give it.
    StorePictures {
        folder: PathBuf,
        pictures: Vec<(String, Vec<u8>)>,
    },
    /// Rename `config` aside while it holds `expected`.
    HandOver {
        config: PathBuf,
        expected: Vec<u8>,
        seconds: u64,
    },
    /// Rename the handed-over file back to `config.ini`.
    HandBack {
        from: PathBuf,
        to: PathBuf,
    },
    /// Move the pictures of `images` nothing names into `held`: not `used`,
    /// nor named by any of `places`, a file or the files directly in a
    /// folder.
    RemoveUnusedImages {
        images: PathBuf,
        held: PathBuf,
        used: Vec<String>,
        places: Vec<PathBuf>,
    },
    /// Put the pictures `held` keeps back into `images`: every one when the
    /// person asks, else those of `only`, which became named while a sweep
    /// moved them.
    RestoreImages {
        images: PathBuf,
        held: PathBuf,
        only: Option<Vec<String>>,
    },
}

/// Why an export was not written.
pub(in crate::app) enum ExportFailed {
    /// The place is one of Hexway's own.
    HexwayOwn,
    Other(String),
}

/// Why an import could not be planned.
pub(in crate::app) enum PlanFailed {
    Read(String),
    Refused(ImportRefusal),
}

/// An import planned, or why not, with what it was planned for.
pub(in crate::app) struct Planned {
    pub(in crate::app) path: PathBuf,
    pub(in crate::app) mode: ImportMode,
    pub(in crate::app) generation: u64,
    pub(in crate::app) plan: Result<ImportPlan, PlanFailed>,
}

/// What a job came to.
pub(in crate::app) enum SetupIoOutcome {
    Exported(Result<PathBuf, ExportFailed>),
    Planned(Box<Planned>),
    /// Each picture's name in the records with the name it was stored
    /// under, which differs only when another picture held that name.
    PicturesStored(Result<Vec<(String, String)>, String>),
    HandedOver(Result<PathBuf, HandoverMove>),
    /// The file renamed back, with its bytes read at once, or why not.
    HandedBack(Result<Option<Vec<u8>>, MoveRefused>),
    ImagesRemoved(Result<ImageSweep, String>),
    /// Pictures put back, and whether the person asked for every one.
    ImagesRestored(Result<ImageRestore, String>, bool),
}

/// The worker while jobs run, and how many have no outcome yet.
pub(in crate::app) struct SetupIoWorker {
    pub(in crate::app) worker: RequestWorker<SetupIoJob>,
    outcomes: OutcomeQueue<SetupIoOutcome>,
    waiting: usize,
}

/// Serve one job, on the worker.
fn serve(job: SetupIoJob) -> SetupIoOutcome {
    match job {
        SetupIoJob::Export {
            path,
            mut text,
            images,
            own_folders,
        } => {
            for (name, file) in images {
                let Ok(bytes) = std::fs::read(&file) else {
                    continue;
                };
                let fits = bytes.len() <= PICTURE_CAP
                    && text.len() + bytes.len().div_ceil(3) * 4 < BUNDLE_CAP;
                if fits {
                    text.push_str(&image_record(&name, &bytes));
                }
            }
            let saved = save_bundle(&path, &text, &own_folders).map_err(|error| match error {
                BundleSaveFailed::HexwayOwn => ExportFailed::HexwayOwn,
                other => ExportFailed::Other(format!("{other:?}")),
            });
            SetupIoOutcome::Exported(saved.map(|()| path))
        }
        SetupIoJob::Plan(job) => SetupIoOutcome::Planned(Box::new(plan_import(*job))),
        SetupIoJob::StorePictures { folder, pictures } => {
            let stored = pictures
                .iter()
                .map(|(name, bytes)| {
                    store_image(&folder, bytes)
                        .map(|stored| (name.clone(), stored))
                        .map_err(|error| error.to_string())
                })
                .collect();
            SetupIoOutcome::PicturesStored(stored)
        }
        SetupIoJob::HandOver {
            config,
            expected,
            seconds,
        } => SetupIoOutcome::HandedOver(rename_aside(&config, &expected, seconds)),
        SetupIoJob::HandBack { from, to } => SetupIoOutcome::HandedBack(
            rename_keeping_others(&from, &to).map(|()| std::fs::read(&to).ok()),
        ),
        SetupIoJob::RemoveUnusedImages {
            images,
            held,
            used,
            places,
        } => {
            let now = (SystemTime::now(), rename_never_replacing as KeepingRename);
            let swept = remove_unused_images(&images, &held, (used, &places), now);
            SetupIoOutcome::ImagesRemoved(swept.map_err(|error| error.to_string()))
        }
        SetupIoJob::RestoreImages { images, held, only } => {
            let now = (SystemTime::now(), rename_never_replacing as KeepingRename);
            let restored = restore_images(&images, &held, only.as_deref(), now);
            SetupIoOutcome::ImagesRestored(restored.map_err(|error| error.to_string()), only.is_none())
        }
    }
}

/// Read the file of `job`, refusing one over the cap before reading it, and
/// plan its import.
fn plan_import(job: ImportJob) -> Planned {
    let ImportJob {
        path,
        store,
        held_ids,
        chords,
        apps,
        mode,
        generation,
    } = job;
    let read = match std::fs::metadata(&path) {
        Ok(metadata) if metadata.len() as usize > BUNDLE_CAP => {
            Err(PlanFailed::Refused(ImportRefusal::Unreadable))
        }
        Ok(_) => std::fs::read(&path).map_err(|error| PlanFailed::Read(error.to_string())),
        Err(error) => Err(PlanFailed::Read(error.to_string())),
    };
    let plan = read.and_then(|bytes| {
        let mut source = SystemIdSource::new();
        let lookup = AppLookup::new(apps.as_deref().unwrap_or_default());
        let healed = |program: &str| program_pin(program, &lookup).and_then(|app| Some((app.target, app.target_path?)));
        let context = ImportContext {
            source: &mut source,
            held_ids: &held_ids,
            chords: &chords,
            mode,
            healed: apps.is_some().then_some(&healed),
        };
        import_bundle(&store, &bytes, context).map_err(PlanFailed::Refused)
    });
    Planned {
        path,
        mode,
        generation,
        plan,
    }
}

impl AppState {
    /// Hand `job` to the `setup-io` worker, started for it when none runs.
    pub(in crate::app::state) fn run_setup_io(&mut self, job: SetupIoJob) -> bool {
        if self.workers.setup_io.is_none() {
            let outcomes = outcome_queue();
            let poster = self.host.handle().worker_poster();
            let spawned = RequestWorker::spawn(
                "setup-io",
                ServeOrder::InOrder,
                std::sync::Arc::clone(&outcomes),
                move || {
                    let _ = poster.post_signal(SystemEvent::WorkResultsReady);
                },
                |job, _| serve(job),
            );
            match spawned {
                Ok(worker) => {
                    let waiting = 0;
                    self.workers.setup_io = Some(SetupIoWorker {
                        worker,
                        outcomes,
                        waiting,
                    });
                }
                Err(error) => {
                    eprintln!("hexway: the setup file worker could not start: {error}");
                    return false;
                }
            }
        }
        let Some(setup_io) = self.workers.setup_io.as_mut() else {
            return false;
        };
        let requested = setup_io.worker.request(job);
        if requested {
            setup_io.waiting += 1;
        }
        requested
    }

    /// Take what the `setup-io` worker finished; let it go once nothing it
    /// was handed waits.
    pub(in crate::app::state) fn drain_setup_io(&mut self) {
        let Some(setup_io) = self.workers.setup_io.as_mut() else {
            return;
        };
        let outcomes = take_outcomes(&setup_io.outcomes);
        if outcomes.is_empty() {
            return;
        }
        setup_io.waiting = setup_io.waiting.saturating_sub(outcomes.len());
        if setup_io.waiting == 0 {
            self.workers.setup_io = None;
        }
        for outcome in outcomes {
            match outcome {
                SetupIoOutcome::Exported(written) => self.on_exported(written),
                SetupIoOutcome::Planned(planned) => self.on_planned(*planned),
                SetupIoOutcome::PicturesStored(stored) => self.on_pictures_stored(stored),
                SetupIoOutcome::HandedOver(moved) => self.on_handed_over(moved),
                SetupIoOutcome::HandedBack(moved) => self.on_handed_back(moved),
                SetupIoOutcome::ImagesRemoved(swept) => self.on_images_removed(swept),
                SetupIoOutcome::ImagesRestored(restored, asked) => self.on_images_restored(restored, asked),
            }
        }
    }
}
