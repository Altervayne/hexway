//! What Hexpick's writer reports, apart from Hexway's own save signal: a
//! save lands as the session's new baseline, a file that changed on disk
//! reloads with the unsaved changes replayed, and a save refused or failed is
//! said once on the settings window's status line and on the error stream,
//! with no path in it.

// -- Crate Imports --
use crate::app::request_worker::take_outcomes;
use crate::app::state::AppState;
use crate::config::{HexpickDisk, HexpickSave};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

impl AppState {
    /// The writer finished one or more saves.
    pub(in crate::app::state) fn on_hexpick_saves_finished(&mut self) {
        let outcomes = take_outcomes(&self.settings_app.hexpick.outcomes);
        let mut changed = false;
        for outcome in outcomes {
            match outcome {
                HexpickSave::Saved { revision, bytes } => {
                    if let Some(session) = self.settings_app.hexpick.session.as_mut() {
                        session.saved(revision, bytes);
                    }
                }
                HexpickSave::ChangedOnDisk { bytes } => {
                    let disk = self.settings_app.hexpick.session.as_mut().map(|session| session.changed_on_disk(bytes));
                    changed |= self.take_disk_change(disk);
                }
                HexpickSave::Locked(refused) => {
                    eprintln!("hexway: Hexpick's settings.ini was not saved: {refused}");
                    let words = if refused.is_held() { copy::SCREEN_TOOLS_IN_USE } else { copy::SCREEN_TOOLS_NOT_SAVED };
                    self.announce_in_settings(Phrase::new(words), None);
                }
                HexpickSave::Refused(refused) => {
                    eprintln!("hexway: Hexpick's settings.ini was not saved: {refused:?}");
                    self.announce_in_settings(Phrase::new(copy::SCREEN_TOOLS_NOT_SAVED), None);
                }
                HexpickSave::Failed(failed) => {
                    eprintln!("hexway: Hexpick's settings.ini was not saved: {failed:?}");
                    self.announce_in_settings(Phrase::new(copy::SCREEN_TOOLS_NOT_SAVED), None);
                }
            }
        }
        if changed {
            self.follow_hexpick_change();
        }
    }

    /// What the file on disk turned out to be: a reload is handed on and
    /// applied; what the session wrote itself, or already holds, leaves
    /// whatever it still owes the file to be handed to the writer again; a
    /// file that does not decode is said, and left as it is. Returns whether
    /// the store changed.
    pub(in crate::app::state) fn take_disk_change(&mut self, disk: Option<HexpickDisk>) -> bool {
        match disk {
            Some(HexpickDisk::Reloaded(commit)) => {
                self.hand_to_hexpick_writer(commit.snapshot, commit.refused);
                true
            }
            Some(HexpickDisk::Unchanged | HexpickDisk::OwnWrite) => {
                let owed = self.settings_app.hexpick.session.as_mut().map(|session| session.snapshot_unsaved());
                if let Some(owed) = owed {
                    self.hand_to_hexpick_writer(owed.snapshot, owed.refused);
                }
                false
            }
            Some(HexpickDisk::Unreadable) => {
                eprintln!("hexway: Hexpick's settings.ini does not decode, so it is left as it is and nothing is saved");
                self.announce_in_settings(Phrase::new(copy::SCREEN_TOOLS_UNREADABLE), None);
                false
            }
            None => false,
        }
    }
}
