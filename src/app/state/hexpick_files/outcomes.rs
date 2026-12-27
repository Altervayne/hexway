//! What the side files' writers report, apart from Hexway's own save signal:
//! a save lands as its session's new baseline, a file that changed on disk
//! reloads with the unsaved changes replayed, and a save refused or failed is
//! said once on the settings window's status line and on the error stream,
//! with no path in it.

// -- Crate Imports --
use super::SettingsFile;
use super::sides::{SIDES, in_use_words, not_saved_words, unreadable_words};
use crate::app::request_worker::take_outcomes;
use crate::app::state::AppState;
use crate::config::{HexpickDisk, HexpickSave};
use crate::ui::copy::Phrase;

impl AppState {
    /// A side file's writer finished one or more saves.
    pub(in crate::app::state) fn on_hexpick_saves_finished(&mut self) {
        let mut changed = false;
        for file in SIDES {
            changed |= self.take_side_outcomes(file);
        }
        if changed {
            self.follow_hexpick_change();
        }
    }

    /// Take what `file`'s writer reported. Returns whether its store changed.
    fn take_side_outcomes(&mut self, file: SettingsFile) -> bool {
        let Some(side) = self.settings_app.side(file) else {
            return false;
        };
        let (outcomes, name) = (take_outcomes(&side.outcomes), side.file.reported);
        let (mut changed, heard) = (false, !outcomes.is_empty());
        let mut given_up = None;
        for outcome in outcomes {
            given_up = given_up.max(outcome.given_up());
            let session = self.settings_app.side_mut(file).and_then(|side| side.session.as_mut());
            match outcome {
                HexpickSave::Saved { revision, bytes } => {
                    if let Some(session) = session {
                        session.saved(revision, bytes);
                    }
                }
                HexpickSave::ChangedOnDisk { bytes } => {
                    let disk = session.map(|session| session.changed_on_disk(bytes));
                    changed |= self.take_disk_change(file, disk);
                }
                HexpickSave::Locked(_, refused) => {
                    eprintln!("hexway: {name} was not saved: {refused}");
                    let words = if refused.is_held() { in_use_words(file) } else { not_saved_words(file) };
                    self.announce_in_settings(Phrase::new(words), None);
                }
                HexpickSave::Refused(_, refused) => {
                    eprintln!("hexway: {name} was not saved: {refused:?}");
                    self.announce_in_settings(Phrase::new(not_saved_words(file)), None);
                }
                HexpickSave::Failed(_, failed) => {
                    eprintln!("hexway: {name} was not saved: {failed:?}");
                    self.announce_in_settings(Phrase::new(not_saved_words(file)), None);
                }
            }
        }
        if heard && file == SettingsFile::Hexboard {
            self.settle_leaving(given_up);
            self.settle_answer(given_up);
        }
        changed
    }

    /// Hand what `file` still owes the disk to its writer again.
    pub(in crate::app::state) fn save_owed(&mut self, file: SettingsFile) {
        let session = self.settings_app.side_mut(file).and_then(|side| side.session.as_mut());
        if let Some(owed) = session.map(|session| session.snapshot_unsaved()) {
            self.hand_to_side_writer(file, owed.snapshot, owed.refused);
        }
    }

    /// What the side `file` on disk turned out to be: a reload is handed on
    /// and applied; what the session wrote itself, or already holds, leaves
    /// whatever it still owes the file to be handed to the writer again; a
    /// file that does not decode is said, and left as it is. Returns whether
    /// the store changed.
    pub(in crate::app::state) fn take_disk_change(&mut self, file: SettingsFile, disk: Option<HexpickDisk>) -> bool {
        match disk {
            Some(HexpickDisk::Reloaded(commit)) => {
                self.hand_to_side_writer(file, commit.snapshot, commit.refused);
                // A hand edit of Hexboard's file rules the watch once the file
                // is read again: nothing watches it.
                if file == SettingsFile::Hexboard {
                    self.sync_hexboard();
                }
                true
            }
            Some(HexpickDisk::Unchanged | HexpickDisk::OwnWrite) => {
                self.save_owed(file);
                false
            }
            Some(HexpickDisk::Unreadable) => {
                let name = self.settings_app.side(file).map_or("", |side| side.file.reported);
                eprintln!("hexway: {name} does not decode, so it is left as it is and nothing is saved");
                self.announce_in_settings(Phrase::new(unreadable_words(file)), None);
                false
            }
            None => false,
        }
    }
}
