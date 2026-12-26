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
use super::PathUse;
use super::setup_io::{ImportJob, PlanFailed, Planned, SetupIoJob};
use super::setup_glass::glass_line;
use super::setup_words::{import_counts, import_run_lines, kept_mode_line, left_out_lines, refusal_line, removed_counts, ring_lines};
use crate::config::{
    BackupPin, ImportMode, ImportPlan, StoreOperation, direction_marks_shown, image_reference, image_reference_text,
};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{ImportPreview, PathKind, ReviewLine};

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
            // Until the list is complete nothing heals.
            apps: self.apps.is_known().then(|| self.apps.list().to_vec()),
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
        let shown_whole = |line: String| ReviewLine::from(direction_marks_shown(&line));
        let mut lines = vec![shown_whole(if can_import {
            catalog.fill(copy::IMPORT_ADDS, [&import_counts(plan, catalog)])
        } else {
            catalog.text(copy::IMPORT_NOTHING).to_owned()
        })];
        let app_name = |name: &str| self.apps.app_name(name);
        lines.extend(import_run_lines(&plan.runs, catalog, &app_name));
        lines.extend(ring_lines(&plan.ring, catalog, &app_name));
        lines.extend(left_out_lines(plan, catalog).into_iter().map(shown_whole));
        lines.extend(kept_mode_line(plan, self.settings.effective.look.mode, catalog).map(shown_whole));
        lines.extend(glass_line(plan, self.settings.session.store(), &self.settings.config_file, catalog).map(shown_whole));
        lines.push(catalog.text(copy::IMPORT_TAKEOVER).to_owned().into());
        let replace = shown.mode == ImportMode::ReplacePages;
        let removes = if replace {
            removed_counts(plan, catalog)
        } else {
            String::new()
        };
        if !removes.is_empty() {
            lines.insert(1, shown_whole(catalog.fill(copy::IMPORT_REMOVES, [&removes])));
            if plan.removes.handed_over > 0 {
                let handed_over = copy::IMPORT_REMOVES_HANDED_OVER;
                let count = plan.removes.handed_over;
                lines.insert(2, Phrase::counted(handed_over, count).render(catalog).into());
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
        let healed_trust = self.heal_within(&mut plan.operations);
        let label = Phrase::new(copy::STEP_IMPORT);
        let pin = Some(BackupPin::BeforeImport);
        let what = import_counts(&plan, self.catalog());
        let Some(serial) = self.commit_settings_change(label, plan.operations, None, pin) else {
            self.refresh_settings_window();
            return;
        };
        self.carry_healed_trust(&healed_trust);
        self.refresh_window_lists();
        self.refresh_start_layout(Default::default());
        let line = Phrase::new(copy::SETUP_IMPORTED).with("what", what);
        self.announce_with_undo(line, serial);
    }
}

/// `operation` with each picture of `renamed` named as it was stored.
fn rename_pictures(operation: &mut StoreOperation, renamed: &[(String, String)]) {
    let stored_as = |value: &str| {
        let named = image_reference(value)?;
        renamed
            .iter()
            .find(|(planned, stored)| planned == named && planned != stored)
            .map(|(_, stored)| image_reference_text(stored))
    };
    match operation {
        StoreOperation::InsertRecord { lines, .. } => {
            for line in lines.iter_mut() {
                let renamed_line = line
                    .split_once(" = ")
                    .and_then(|(key, value)| stored_as(value).map(|value| format!("{key} = {value}")));
                if let Some(renamed_line) = renamed_line {
                    *line = renamed_line;
                }
            }
        }
        StoreOperation::SetKey { value, .. } => {
            if let Some(stored) = stored_as(value) {
                *value = stored;
            }
        }
        _ => {}
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::rename_pictures;
    use crate::config::StoreOperation;

    #[test]
    fn a_picture_stored_under_another_name_is_renamed_whatever_the_case_of_its_kind() {
        let renamed = [("9f3c0a17e2b4d861.png".to_owned(), "9f3c0a17e2b4d861-2.png".to_owned())];
        let mut record = StoreOperation::InsertRecord {
            section: "tile.t".to_owned(),
            lines: vec!["[tile.t]".to_owned(), "icon = Image:9f3c0a17e2b4d861.png".to_owned()],
            after: None,
        };
        rename_pictures(&mut record, &renamed);
        let StoreOperation::InsertRecord { lines, .. } = &record else {
            panic!("a record");
        };
        assert_eq!(lines[1], "icon = image:9f3c0a17e2b4d861-2.png");
        let mut key = StoreOperation::SetKey {
            section: "look".to_owned(),
            key: "start_button_icon".to_owned(),
            value: "IMAGE:9f3c0a17e2b4d861.png".to_owned(),
        };
        rename_pictures(&mut key, &renamed);
        assert!(matches!(&key, StoreOperation::SetKey { value, .. } if value == "image:9f3c0a17e2b4d861-2.png"));
    }
}
