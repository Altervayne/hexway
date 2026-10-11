//! The handover's renames as they come back from the `setup-io` worker:
//! `config.ini` renamed aside once its step is saved, only while it holds the
//! exact bytes the look-the-same check read, and renamed back before an Undo
//! walks the step. An Undo asked for while a rename is on its way waits for
//! it, and says so; a rename back that lands when the step can no longer be
//! walked says what it did rather than that nothing happened.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::super::AppState;
use super::handover_files::HandoverMove;
use super::setup_io::SetupIoJob;
use crate::config::default_config_path;
use crate::platform::MoveRefused;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

impl AppState {
    /// Hand the rename of `config.ini` to the worker, with the bytes the
    /// handover was checked against.
    pub(super) fn rename_aside(&mut self) {
        let (Some(config), Some(expected)) = (
            default_config_path(),
            self.settings_app.handover.checked.clone(),
        ) else {
            self.on_handed_over(Err(HandoverMove::Changed));
            return;
        };
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        let job = SetupIoJob::HandOver {
            config,
            expected,
            seconds,
        };
        if self.run_setup_io(job) {
            self.settings_app.handover.moving = true;
        } else {
            self.on_handed_over(Err(HandoverMove::Refused(MoveRefused::Failed(0))));
        }
    }

    /// The worker renamed `config.ini`, or could not: a rename that did not
    /// happen takes the step back out.
    pub(in crate::app::state) fn on_handed_over(&mut self, moved: Result<PathBuf, HandoverMove>) {
        let state = &mut self.settings_app.handover;
        let undo_waiting = state.aside_landed();
        let step = state.step.clone();
        match moved {
            Ok(renamed) => {
                let file = renamed
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.settings_app.handover.renamed = Some(renamed);
                let newest = step.as_ref().map(|(id, _)| *id);
                for tile in step.map(|(_, tiles)| tiles).unwrap_or_default() {
                    self.grant_record_trust(&tile);
                }
                let done = if self.settings_app.handover.rename_only {
                    copy::HANDOVER_RENAMED_ONLY
                } else {
                    copy::HANDOVER_DONE
                };
                self.announce_in_settings(Phrase::new(done).with("file", file), None);
                if undo_waiting && newest == self.settings_app.history.newest_undo_id() {
                    self.walk_settings_history(true);
                }
            }
            Err(error) => {
                let line = match error {
                    HandoverMove::Changed => copy::HANDOVER_NOT_SAME,
                    HandoverMove::Refused(error) => {
                        eprintln!("hexway: config.ini could not be renamed: {error}");
                        copy::HANDOVER_NOT_RENAMED
                    }
                };
                self.settings_app.handover.step = None;
                if let Some((step, _)) = step {
                    self.take_step_back(step);
                }
                self.announce_in_settings(Phrase::new(line), None);
            }
        }
    }

    /// The worker renamed the file back, or could not: once it has, its
    /// bytes are taken at once rather than when the watch notices, and the
    /// handover's Undo walks its step, while it is still the newest.
    pub(in crate::app::state) fn on_handed_back(
        &mut self,
        moved: Result<Option<Vec<u8>>, MoveRefused>,
    ) {
        self.settings_app.handover.back_landed(moved.is_ok());
        let bytes = match moved {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("hexway: config.ini could not be renamed back: {error}");
                let line = match error {
                    MoveRefused::NameTaken => copy::HANDOVER_BACK_TAKEN,
                    MoveRefused::Failed(_) => copy::HANDOVER_BACK_FAILED,
                };
                self.announce_in_settings(Phrase::new(line), None);
                return;
            }
        };
        let changed = self.take_config_bytes(bytes);
        let step = self.settings_app.handover.step.as_ref().map(|(id, _)| *id);
        if step.is_some() && self.settings_app.history.newest_undo_id() == step {
            self.walk_settings_history(true);
        } else {
            if changed {
                self.apply_settings_change();
            }
            // config.ini has its name back and wins again; the copies stay.
            self.announce_in_settings(Phrase::new(copy::HANDOVER_BACK_ONLY), None);
        }
    }
}
