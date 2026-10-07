//! Where settings changes come from while Hexway runs, and where they go: a
//! look row commits an edit, the writer saves it off the UI thread, and the
//! folder watch reads hand edits to either file. Every source ends in the same
//! live apply. The watch and the writer report through pending events, so a
//! report that lands while a handler runs is delayed, never lost.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::AppState;
use crate::app::settings_watch::{WatchedFiles, spawn_settings_watch, take_watched_bytes};
use crate::app::request_worker::take_outcomes;
use crate::app::settings_writer::{FLUSH_TIMEOUT, SettingsWriter, flush_writer};
use crate::config::{
    Committed, DiskChange, Edit, SaveOutcome, default_config_path, reload_config_file,
    settings_changed_on_disk,
};
use crate::error::Error;
use crate::platform::{WatchedChanges, set_session_end_action};

// ###########
// # Workers #
// ###########

impl AppState {
    /// Start the settings writer, when there is somewhere to save, and the
    /// watch on the settings folder.
    pub(super) fn spawn_settings_workers(&mut self) -> Result<(), Error> {
        if let Some(paths) = self.settings.paths.clone() {
            if paths.backup_directory.is_some() {
                let writer = SettingsWriter::spawn(
                    paths,
                    self.host.handle().worker_poster(),
                    Arc::clone(&self.settings.save_outcomes),
                )
                .map_err(crate::app::Error::from)?;
                // Windows may end the process soon after the session ends, so
                // the edits the debounce holds are saved then, bounded in time.
                let commands = writer.command_sender();
                set_session_end_action(move || flush_writer(&commands, FLUSH_TIMEOUT));
                self.workers.settings_writer = Some(writer);
            }
        }
        self.ensure_settings_watch();
        Ok(())
    }

    /// Keep a watch on the settings folder. While that folder does not exist,
    /// the folder above it is watched for it to appear instead, and the watch
    /// moves into it once it does: whoever creates it, a hand edit or the first
    /// save, the edits made there apply live. A watch that is already in place
    /// for the mode the folder calls for is left alone; one that ended on its
    /// own is removed first by `restart_ended_watch`.
    pub(super) fn ensure_settings_watch(&mut self) {
        let Some(paths) = &self.settings.paths else {
            return;
        };
        let (Some(folder), Some(config_file)) = (paths.folder(), default_config_path()) else {
            return;
        };
        let (watched_folder, changes) = if folder.is_dir() {
            (folder, WatchedChanges::Files)
        } else {
            match folder.parent() {
                Some(parent) if parent.is_dir() => (parent, WatchedChanges::Folders),
                _ => return,
            }
        };
        if self.workers.settings_watch.is_some() && self.settings.watching_for == Some(changes) {
            return;
        }
        let files = WatchedFiles {
            folder: watched_folder.to_path_buf(),
            changes,
            settings_file: paths.settings_file.clone(),
            config_file,
        };
        // The old watch stops and joins before the new one starts.
        self.workers.settings_watch = None;
        self.settings.watching_for = None;
        let poster = self.host.handle().worker_poster();
        match spawn_settings_watch(files, poster, Arc::clone(&self.settings.watch_slot)) {
            Ok(watch) => {
                self.workers.settings_watch = Some(watch);
                self.settings.watching_for = Some(changes);
            }
            Err(error) => eprintln!(
                "hexway: the settings watch could not start: {error}; edits apply when \
                 Hexway restarts"
            ),
        }
    }

    /// The watch stopped on its own: remove it, then arm the watch the folder
    /// calls for now if the restart guard allows. When it does not, the next
    /// save arms it.
    fn restart_ended_watch(&mut self) {
        // Joins the thread that ended; it has nothing left to do.
        self.workers.settings_watch = None;
        let Some(ended) = self.settings.watching_for.take() else {
            return;
        };
        let Some(folder) = self.settings.paths.as_ref().and_then(|paths| paths.folder()) else {
            return;
        };
        let wanted = if folder.is_dir() {
            WatchedChanges::Files
        } else {
            WatchedChanges::Folders
        };
        if self.settings.watch_restarts.after_end(ended, wanted) {
            self.ensure_settings_watch();
        }
    }
}

// ###########
// # Changes #
// ###########

impl AppState {
    /// Commit one look change made in the app, save it, and apply it.
    pub(super) fn commit_look(&mut self, edit: Edit) {
        match self.settings.session.commit(&[edit]) {
            Ok(committed) => {
                self.hand_to_writer(committed);
                self.apply_settings_change();
            }
            Err(refused) => eprintln!("hexway: the look change was not made: {refused}"),
        }
    }

    /// The watch read the files after a change: reload whichever changed, then
    /// apply.
    pub(super) fn on_watched_files_changed(&mut self) {
        let Some(read) = take_watched_bytes(&self.settings.watch_slot) else {
            return;
        };
        let ended = read.ended;
        let mut changed = match read.settings {
            Ok(bytes) => self.reload_settings_from(bytes),
            Err(error) => {
                eprintln!(
                    "hexway: settings.ini could not be read after a change ({error}); keeping \
                     the current settings"
                );
                false
            }
        };
        match read.config {
            Ok(bytes) if bytes != self.settings.config_file_bytes => {
                if let Some(config_file) = reload_config_file(bytes.as_deref()) {
                    self.settings.config_file = config_file;
                    changed = true;
                }
                self.settings.config_file_bytes = bytes;
            }
            Ok(_) => {}
            Err(error) => eprintln!(
                "hexway: config.ini could not be read after a change ({error}); keeping the \
                 last good config.ini"
            ),
        }
        // The settings folder may just have appeared, or gone.
        if ended {
            self.restart_ended_watch();
        } else {
            self.ensure_settings_watch();
        }
        if changed {
            self.apply_settings_change();
        }
    }

    /// The writer finished one or more saves.
    pub(super) fn on_settings_save_finished(&mut self) {
        let mut changed = false;
        for outcome in take_outcomes(&self.settings.save_outcomes) {
            match outcome {
                SaveOutcome::Saved { revision, bytes } => {
                    self.settings.session.saved(revision, bytes);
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
                    if !self.settings.reported_save_problems.contains(&line) {
                        eprintln!("{line}");
                        self.settings.reported_save_problems.push(line);
                    }
                }
                SaveOutcome::Failed(failed) => eprintln!("{failed}"),
            }
        }
        // A first save may just have created the folder the watch needs.
        self.ensure_settings_watch();
        if changed {
            self.apply_settings_change();
        }
    }

    /// Bring the session up to date with `settings.ini` as it is on disk,
    /// handing a replayed snapshot to the writer. Returns whether anything
    /// reloaded.
    fn reload_settings_from(&mut self, bytes: Option<Vec<u8>>) -> bool {
        match settings_changed_on_disk(&mut self.settings.session, bytes) {
            DiskChange::Reloaded { committed, .. } => {
                self.hand_to_writer(committed);
                true
            }
            DiskChange::Unchanged | DiskChange::OwnWrite | DiskChange::Unreadable { .. } => {
                false
            }
        }
    }

    /// Report a refusal to save, once per reason, and send a snapshot to the
    /// writer.
    fn hand_to_writer(&mut self, committed: Committed) {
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
