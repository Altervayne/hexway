//! What the settings writer reports, and the path every snapshot takes to
//! it: a save lands as the session's new baseline (and Start's "Saved"), a
//! file that changed on disk reloads and replays, a refusal or a failure is
//! said once. A file deleted or emptied under Hexway leaves a pinned copy of
//! what it last held, and clears Start's history.

// -- Crate Imports --
use super::AppState;
use crate::app::request_worker::take_outcomes;
use crate::config::{Committed, DiskChange, History, SaveOutcome, settings_changed_on_disk};

impl AppState {
    /// The writer finished one or more saves.
    pub(super) fn on_settings_save_finished(&mut self) {
        let mut changed = false;
        for outcome in take_outcomes(&self.settings.save_outcomes) {
            match outcome {
                SaveOutcome::Saved { revision, bytes } => {
                    self.settings.session.saved(revision, bytes);
                    self.after_save(revision);
                    self.settings.writer_refusal = None;
                    self.start.start.note_saved(true, std::time::Instant::now());
                }
                SaveOutcome::ChangedOnDisk { bytes } => {
                    if self.reload_settings_from(bytes) {
                        changed = true;
                    } else {
                        // Nothing reloaded: the file holds an earlier save of
                        // Hexway's own, or does not decode. Edits made since go
                        // to the writer again, or their refusal is reported.
                        let committed = self.settings.session.snapshot_unsaved();
                        self.hand_to_writer(committed);
                    }
                }
                SaveOutcome::Refused(refused) => {
                    let line = refused.to_string();
                    self.settings.writer_refusal = Some(refused);
                    if !self.settings.reported_save_problems.contains(&line) {
                        eprintln!("{line}");
                        self.settings.reported_save_problems.push(line);
                    }
                }
                SaveOutcome::Failed(failed) => {
                    eprintln!("{failed}");
                    self.start
                        .start
                        .note_saved(false, std::time::Instant::now());
                }
            }
        }
        // A first save may just have created the folder the watch needs.
        self.ensure_settings_watch();
        self.refresh_settings_window();
        if changed {
            self.apply_settings_change();
        }
    }

    /// Bring the session up to date with `settings.ini` as it is on disk,
    /// handing a replayed snapshot to the writer. Returns whether anything
    /// reloaded.
    pub(super) fn reload_settings_from(&mut self, bytes: Option<Vec<u8>>) -> bool {
        match settings_changed_on_disk(&mut self.settings.session, bytes) {
            DiskChange::Reloaded {
                committed,
                kept_content,
                emptied,
                ..
            } => {
                // A file deleted or emptied under Hexway: the last bytes Hexway
                // loaded or wrote go into a pinned save point at once, since
                // rolling ones can be ten minutes old. Start's history speaks
                // of records that are gone, so it goes too.
                if let (Some(kept), Some(writer)) = (kept_content, &self.workers.settings_writer) {
                    writer.keep_copy(kept);
                }
                if emptied {
                    self.start_history = History::new();
                    self.start.start.set_history(false, false);
                }
                self.hand_to_writer(committed);
                true
            }
            DiskChange::Unchanged | DiskChange::OwnWrite | DiskChange::Unreadable { .. } => false,
        }
    }

    /// Report a refusal to save, once per reason, and send a snapshot to the
    /// writer.
    pub(super) fn hand_to_writer(&mut self, committed: Committed) {
        if self.withheld_for_trial(&committed) {
            if let Some(refused) = committed.refused {
                eprintln!("{refused}");
            }
            return;
        }
        if let Some(refused) = committed.refused {
            eprintln!("{refused}");
        }
        let Some(snapshot) = committed.snapshot else {
            return;
        };
        match &self.workers.settings_writer {
            Some(writer) => writer.save(snapshot),
            None => {
                eprintln!("hexway: settings.ini is not saved: the settings writer is not running")
            }
        }
    }
}
