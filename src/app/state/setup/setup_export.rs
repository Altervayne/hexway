//! Exporting a setup. "Export..." opens a review before anything is asked:
//! the parts, each taken or left (hives and screens left unless taken), and
//! every command line the file would carry, in full, with its pictures and
//! the routines it leaves out. "Save..." then asks where with the Save
//! dialog, builds the file from the settings as they are, and hands it to
//! the `setup-io` worker with the pictures it names, which it reads, and the
//! folders it may never write into.

// -- Std Imports --
use std::path::PathBuf;
use std::rc::Rc;

// -- Crate Imports --
use super::super::AppState;
use super::PathUse;
use super::setup_io::{ExportFailed, SetupIoJob};
use super::setup_words::{ring_lines, run_line};
use crate::config::{BundlePart, ExportPlan, Personal, direction_marks_shown, export_bundle, image_file, utc_stamp};
use crate::locale::{TemplateKey, TextKey};
use crate::platform::{SaveKind, SaveWords, SystemEvent, pick_save_path};
use crate::ui::{ExportReview, ReviewLine};
use crate::ui::copy::{Phrase, routine_name};
use crate::ui::settings_copy as copy;

const SAVE_TITLE: TextKey = TextKey::new("settings.setup_file.save_title");
const FILE_TYPE: TextKey = TextKey::new("settings.setup_file.file_type");
const FILE_NAME: TemplateKey<1> = TemplateKey::new("settings.setup_file.file_name", ["date"]);

pub(super) fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

impl AppState {
    /// The file the parts chosen now would make.
    fn export_plan(&self, parts: &[BundlePart]) -> ExportPlan {
        let profile = std::env::var("USERPROFILE").ok();
        export_bundle(
            self.settings.session.store(),
            parts,
            &self.settings.config_file.launcher.entries,
            profile.as_deref(),
            &utc_stamp(now_seconds()),
        )
    }

    /// Open the export's review, its parts as the default takes them, in
    /// place of an import's preview.
    pub(in crate::app::state) fn export_setup(&mut self) {
        self.settings_app.setup_files.close_import();
        self.settings_app.setup_files.export = Some(BundlePart::DEFAULT.to_vec());
        self.refresh_settings_window();
    }

    /// Take or leave the part at `index` of the review's list.
    pub(in crate::app::state) fn toggle_export_part(&mut self, index: usize) {
        let Some(parts) = self.settings_app.setup_files.export.as_mut() else {
            return;
        };
        let Some(part) = BundlePart::ALL.get(index).copied() else {
            return;
        };
        match parts.iter().position(|held| *held == part) {
            Some(place) => {
                parts.remove(place);
            }
            None => parts.push(part),
        }
        parts.sort_by_key(|held| BundlePart::ALL.iter().position(|part| part == held));
        self.refresh_settings_window();
    }

    /// The review, for the settings window; `None` while no export is open.
    pub(in crate::app::state) fn export_review(&self) -> Option<ExportReview> {
        let parts = self.settings_app.setup_files.export.as_ref()?;
        let plan = self.export_plan(parts);
        let catalog = self.catalog();
        let shown_whole = |line: String| ReviewLine::from(direction_marks_shown(&line));
        let mut lines = vec![ReviewLine::from(Phrase::counted(copy::EXPORT_RUNS, plan.runs.len()).render(catalog))];
        let app_name = |name: &str| self.apps.app_name(name);
        lines.extend(plan.runs.iter().map(|run| run_line(run, catalog, &app_name)));
        lines.extend(ring_lines(&plan.ring, catalog, &app_name));
        if !plan.images.is_empty() {
            lines.push(Phrase::counted(copy::EXPORT_PICTURES, plan.images.len()).render(catalog).into());
        }
        lines.extend(plan.left_out.iter().map(|name| {
            let name = routine_name(name, catalog);
            shown_whole(catalog.fill(copy::EXPORT_HIVE_ROUTINE, [&name]))
        }));
        lines.extend(plan.personal.iter().map(|personal| shown_whole(match personal {
            Personal::Title(title) => catalog.fill(copy::EXPORT_TITLE, [title]),
            Personal::FileLink(link) => catalog.fill(copy::EXPORT_FILE_LINK, [link]),
            Personal::ProfileArgument(argument) => {
                catalog.fill(copy::EXPORT_PROFILE_ARGUMENT, [argument])
            }
        })));
        lines.push(catalog.text(copy::EXPORT_PROFILE).to_owned().into());
        Some(ExportReview {
            parts: BundlePart::ALL
                .into_iter()
                .map(|part| (part, parts.contains(&part)))
                .collect(),
            lines,
        })
    }

    /// Close the review; nothing is written.
    pub(in crate::app::state) fn cancel_export(&mut self) {
        self.settings_app.setup_files.export = None;
        self.refresh_settings_window();
    }

    /// "Save...": the Save dialog over Settings, outside the handler.
    pub(in crate::app::state) fn save_export(&mut self) {
        let Some(owner) = self
            .settings_app
            .instance
            .as_ref()
            .map(|instance| instance.handle)
        else {
            return;
        };
        if self.runs.dialog_open.get() || self.settings_app.setup_files.export.is_none() {
            return;
        }
        let stamp = utc_stamp(now_seconds());
        let date = stamp.split('T').next().unwrap_or_default();
        let catalog = self.catalog();
        let words = SaveWords {
            title: catalog.text(SAVE_TITLE).to_owned(),
            file_type: catalog.text(FILE_TYPE).to_owned(),
            file_name: format!("{}.ini", catalog.fill(FILE_NAME, [date])),
            kind: SaveKind::Setup,
            folder: None,
        };
        let open = Rc::clone(&self.runs.dialog_open);
        let slot = Rc::clone(&self.runs.picked_path);
        let poster = self.host.handle().worker_poster();
        open.set(true);
        let scheduled = self.host.handle().run_outside_handler(move || {
            let picked = pick_save_path(owner, &words).map_err(|error| error.to_string());
            open.set(false);
            *slot.borrow_mut() = Some((PathUse::ExportSetup, picked));
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        if let Err(error) = scheduled {
            self.runs.dialog_open.set(false);
            eprintln!("hexway: the Save dialog could not be shown: {error}");
        }
    }

    /// Write the setup the review chose to `path`, on the worker.
    pub(in crate::app::state) fn write_setup(&mut self, path: PathBuf) {
        let Some(parts) = self.settings_app.setup_files.export.clone() else {
            return;
        };
        let plan = self.export_plan(&parts);
        let images = match &self.runs.images_folder {
            Some(folder) => plan
                .images
                .into_iter()
                .filter_map(|name| {
                    let file = image_file(folder, &name)?;
                    Some((name, file))
                })
                .collect(),
            None => Vec::new(),
        };
        let mut own_folders: Vec<PathBuf> = self
            .folder_lines()
            .into_iter()
            .map(|folder| PathBuf::from(folder.path))
            .collect();
        own_folders.extend(self.runs.images_folder.clone());
        let job = SetupIoJob::Export {
            path,
            text: plan.text,
            images,
            own_folders,
        };
        if self.run_setup_io(job) {
            self.settings_app.setup_files.export = None;
            self.refresh_settings_window();
        } else {
            self.announce_in_settings(Phrase::new(copy::SETUP_NOT_EXPORTED), None);
        }
    }

    /// The worker wrote the setup file, or could not.
    pub(in crate::app::state) fn on_exported(&mut self, written: Result<PathBuf, ExportFailed>) {
        let line = match written {
            Ok(path) => {
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                Phrase::new(copy::SETUP_EXPORTED).with("file", name)
            }
            Err(ExportFailed::HexwayOwn) => Phrase::new(copy::SETUP_HEXWAY_OWN),
            Err(ExportFailed::Other(error)) => {
                eprintln!("hexway: the setup file was not written: {error}");
                Phrase::new(copy::SETUP_NOT_EXPORTED)
            }
        };
        self.announce_in_settings(line, None);
    }
}
