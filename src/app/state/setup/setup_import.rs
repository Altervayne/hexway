//! Importing a setup. "Import..." asks which file with the Open dialog; the
//! `setup-io` worker reads it and plans the whole import, so a large or
//! hostile file never holds the taskbar up. The plan comes back as a
//! preview and nothing is written until the person confirms: what arrives,
//! what stays out and why, that nothing arrives trusted, and whether Start's
//! pages are added or replaced. Confirming stores the file's pictures first,
//! on the worker, then commits the plan as one step of the settings history
//! with a save point taken first, so it is undone like any change. A plan
//! made before the settings changed is made again rather than committed.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::super::AppState;
use super::super::routine_plan::ask_line_of;
use super::PathUse;
use super::setup_io::{ImportJob, PlanFailed, Planned, SetupIoJob};
use super::setup_words::{import_counts, left_out_lines, refusal_line, removed_counts};
use crate::config::{BackupPin, ImportMode, ImportPlan, StoreOperation};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{ImportPreview, PathKind};

/// An import planned and shown, waiting for the person.
pub(in crate::app::state) struct ImportPreviewState {
    path: PathBuf,
    plan: ImportPlan,
    mode: ImportMode,
    generation: u64,
    /// Confirmed, with its pictures being stored.
    confirmed: bool,
}

/// The export under review, by the parts it takes, and the import shown;
/// one at a time.
#[derive(Default)]
pub(in crate::app::state) struct SetupFilesState {
    pub(in crate::app::state) export: Option<Vec<crate::config::BundlePart>>,
    import: Option<ImportPreviewState>,
}

impl SetupFilesState {
    /// Close the import's preview, unless it was confirmed and is landing.
    pub(super) fn close_import(&mut self) {
        if !self.import.as_ref().is_some_and(|shown| shown.confirmed) {
            self.import = None;
        }
    }
}

impl AppState {
    /// "Import...": the export's review closes, and the Open dialog over
    /// Settings asks for the file to read.
    pub(in crate::app::state) fn import_setup(&mut self) {
        if self.settings_app.setup_files.export.take().is_some() {
            self.refresh_settings_window();
        }
        self.pick_path_for(PathUse::ImportSetup, PathKind::File);
    }

    /// Plan the import of the file at `path` with Start's pages as `mode`
    /// takes them, on the worker.
    pub(in crate::app::state) fn read_setup(&mut self, path: PathBuf, mode: ImportMode) {
        if self.settings.session.save_refusal().is_some() {
            self.announce_in_settings(Phrase::new(copy::SETUP_NOT_IMPORTED), None);
            return;
        }
        let job = ImportJob {
            path,
            store: self.settings.session.store().clone(),
            held_ids: self.held_ids(),
            chords: self.held_chords(),
            mode,
            generation: self.settings.session.generation(),
        };
        if !self.run_setup_io(SetupIoJob::Plan(Box::new(job))) {
            self.announce_in_settings(Phrase::new(copy::SETUP_NOT_IMPORTED), None);
        }
    }

    /// The worker planned an import, or could not: show its preview.
    pub(in crate::app::state) fn on_planned(&mut self, planned: Planned) {
        let Planned {
            path,
            mode,
            generation,
            plan,
        } = planned;
        let plan = match plan {
            Ok(plan) => plan,
            Err(failure) => {
                if let PlanFailed::Read(error) = &failure {
                    eprintln!("hexway: the setup file could not be read: {error}");
                }
                self.settings_app.setup_files.import = None;
                let line = refusal_line(&failure);
                self.announce_in_settings(line, None);
                self.refresh_settings_window();
                return;
            }
        };
        let replanned = self
            .settings_app
            .setup_files
            .import
            .as_ref()
            .is_some_and(|shown| shown.path == path && shown.mode == mode);
        self.settings_app.setup_files.import = Some(ImportPreviewState {
            path,
            plan,
            mode,
            generation,
            confirmed: false,
        });
        if replanned {
            self.announce_in_settings(Phrase::new(copy::SETUP_REPLANNED), None);
        }
        self.refresh_settings_window();
    }

    /// The preview, for the settings window; `None` while no import is shown.
    pub(in crate::app::state) fn import_preview(&self) -> Option<ImportPreview> {
        let shown = self.settings_app.setup_files.import.as_ref()?;
        let catalog = self.catalog();
        let plan = &shown.plan;
        let can_import = !plan.operations.is_empty();
        let mut lines = vec![if can_import {
            catalog.fill(copy::IMPORT_ADDS, [&import_counts(plan, catalog)])
        } else {
            catalog.text(copy::IMPORT_NOTHING).to_owned()
        }];
        if !plan.runs.is_empty() {
            lines.push(catalog.text(copy::IMPORT_RUNS).to_owned());
            let app_name = |name: &str| self.apps.app_name(name);
            lines.extend(plan.runs.iter().map(|run| ask_line_of(run, catalog, &app_name)));
        }
        lines.extend(left_out_lines(plan, catalog));
        let replace = shown.mode == ImportMode::ReplacePages;
        let removes = if replace {
            removed_counts(plan, catalog)
        } else {
            String::new()
        };
        if !removes.is_empty() {
            lines.insert(1, catalog.fill(copy::IMPORT_REMOVES, [&removes]));
            if plan.removes.handed_over > 0 {
                let handed_over = copy::IMPORT_REMOVES_HANDED_OVER;
                let count = plan.removes.handed_over;
                lines.insert(2, Phrase::counted(handed_over, count).render(catalog));
            }
        }
        Some(ImportPreview {
            lines,
            has_pages: plan.pages > 0 || replace,
            replace,
            removes,
            can_import,
        })
    }

    /// Start's pages follow the person's, or replace them: planned again.
    pub(in crate::app::state) fn set_import_mode(&mut self, replace: bool) {
        let Some(shown) = self.settings_app.setup_files.import.as_ref() else {
            return;
        };
        let mode = if replace {
            ImportMode::ReplacePages
        } else {
            ImportMode::AddPages
        };
        if shown.mode != mode && !shown.confirmed {
            let path = shown.path.clone();
            self.read_setup(path, mode);
        }
    }

    /// Close the preview; nothing changes.
    pub(in crate::app::state) fn cancel_import(&mut self) {
        self.settings_app.setup_files.import = None;
        self.refresh_settings_window();
    }

    /// "Import": store the pictures, then commit; a plan made before the
    /// settings changed is made again instead.
    pub(in crate::app::state) fn confirm_import(&mut self) {
        let generation = self.settings.session.generation();
        let Some(shown) = self.settings_app.setup_files.import.as_mut() else {
            return;
        };
        if shown.confirmed || shown.plan.operations.is_empty() {
            return;
        }
        if shown.generation != generation {
            let (path, mode) = (shown.path.clone(), shown.mode);
            self.read_setup(path, mode);
            return;
        }
        let (Some(folder), false) = (
            self.runs.images_folder.clone(),
            shown.plan.pictures.is_empty(),
        ) else {
            self.commit_import(Vec::new());
            return;
        };
        let pictures = shown.plan.pictures.clone();
        shown.confirmed = true;
        if !self.run_setup_io(SetupIoJob::StorePictures { folder, pictures }) {
            self.commit_import(Vec::new());
        }
    }

    /// The worker stored the import's pictures: commit the import with each
    /// picture under the name it was stored as.
    pub(in crate::app::state) fn on_pictures_stored(
        &mut self,
        stored: Result<Vec<(String, String)>, String>,
    ) {
        let renamed = stored.unwrap_or_else(|error| {
            eprintln!("hexway: an imported picture could not be stored: {error}");
            Vec::new()
        });
        self.commit_import(renamed);
    }

    /// Commit the import shown as one step, each picture in `renamed` named
    /// as it was stored.
    fn commit_import(&mut self, renamed: Vec<(String, String)>) {
        let Some(shown) = self.settings_app.setup_files.import.take() else {
            return;
        };
        if self.settings.session.generation() != shown.generation {
            self.read_setup(shown.path, shown.mode);
            return;
        }
        let mut plan = shown.plan;
        for operation in &mut plan.operations {
            rename_pictures(operation, &renamed);
        }
        let label = Phrase::new(copy::STEP_IMPORT);
        let pin = Some(BackupPin::BeforeImport);
        let what = import_counts(&plan, self.catalog());
        let Some(serial) = self.commit_settings_change(label, plan.operations, None, pin) else {
            self.refresh_settings_window();
            return;
        };
        self.refresh_start_layout(Default::default());
        let line = Phrase::new(copy::SETUP_IMPORTED).with("what", what);
        self.announce_with_undo(line, serial);
    }
}

/// `operation` with each picture of `renamed` named as it was stored.
fn rename_pictures(operation: &mut StoreOperation, renamed: &[(String, String)]) {
    let rename = |value: &mut String| {
        for (planned, stored) in renamed.iter().filter(|(planned, stored)| planned != stored) {
            let planned = format!("image:{planned}");
            if value.trim() == planned {
                *value = format!("image:{stored}");
            } else if let Some(key) = value.strip_suffix(&planned) {
                *value = format!("{key}image:{stored}");
            }
        }
    };
    match operation {
        StoreOperation::InsertRecord { lines, .. } => lines.iter_mut().for_each(rename),
        StoreOperation::SetKey { value, .. } => rename(value),
        _ => {}
    }
}
