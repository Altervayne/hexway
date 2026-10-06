//! The settings writer: a thread that saves `settings.ini` off the UI thread,
//! where a folder on a slow or redirected drive can block for seconds. Snapshots
//! arrive on a channel and only the newest waiting one is saved; each outcome
//! is queued for the UI thread and announced with a signal that the re-entrancy
//! guard never drops. A save that fails on I/O is tried again a few times, since
//! an editor or a scanner can hold the file for a moment.

// -- Std Imports --
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime};

// -- Crate Imports --
use super::workers::WorkerSpawnError;
use crate::config::{SaveFailed, SaveOutcome, SaveSnapshot, SettingsPaths, save_snapshot};
use crate::platform::{SystemEvent, WorkerPoster};

/// How many times a save is attempted when it fails on I/O, and the pause
/// between attempts.
const SAVE_ATTEMPTS: u32 = 3;
const SAVE_RETRY_PAUSE: Duration = Duration::from_millis(400);

/// The outcomes the writer has reported and the UI thread has not taken yet.
pub type SaveOutcomes = Arc<Mutex<Vec<SaveOutcome>>>;

/// Take every queued outcome, oldest first.
pub fn take_save_outcomes(outcomes: &SaveOutcomes) -> Vec<SaveOutcome> {
    std::mem::take(&mut *outcomes.lock().unwrap_or_else(PoisonError::into_inner))
}

// ###################
// # Settings writer #
// ###################

/// The running writer. Dropping it closes the channel and joins the thread,
/// which finishes the save in progress first.
pub struct SettingsWriter {
    snapshot_sender: Option<Sender<SaveSnapshot>>,
    thread: Option<JoinHandle<()>>,
}

impl SettingsWriter {
    /// Start the writer for `paths`. Outcomes go to `outcomes`, announced to
    /// the host through `poster`.
    pub fn spawn(
        paths: SettingsPaths,
        poster: WorkerPoster,
        outcomes: SaveOutcomes,
    ) -> Result<SettingsWriter, WorkerSpawnError> {
        let (snapshot_sender, snapshot_receiver) = channel::<SaveSnapshot>();
        let thread = thread::Builder::new()
            .name("settings-writer".to_owned())
            .spawn(move || write_until_closed(&paths, &snapshot_receiver, &poster, &outcomes))
            .map_err(|error| WorkerSpawnError::ThreadCreationFailed {
                worker_name: "settings-writer".to_owned(),
                reason: error.to_string(),
            })?;
        Ok(SettingsWriter {
            snapshot_sender: Some(snapshot_sender),
            thread: Some(thread),
        })
    }

    /// Hand a snapshot to the writer. A newer one handed before this one is
    /// written replaces it.
    pub fn save(&self, snapshot: SaveSnapshot) {
        let sent = self
            .snapshot_sender
            .as_ref()
            .is_some_and(|sender| sender.send(snapshot).is_ok());
        if !sent {
            eprintln!("hexway: the settings writer has stopped; settings.ini is not saved");
        }
    }
}

impl Drop for SettingsWriter {
    fn drop(&mut self) {
        // Closing the channel ends the loop once the save in progress is done.
        drop(self.snapshot_sender.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The writer thread's body: save the newest snapshot waiting, report, repeat.
fn write_until_closed(
    paths: &SettingsPaths,
    snapshots: &Receiver<SaveSnapshot>,
    poster: &WorkerPoster,
    outcomes: &SaveOutcomes,
) {
    let mut first_save_of_session = true;
    while let Ok(snapshot) = snapshots.recv() {
        let snapshot = newest_snapshot(snapshot, std::iter::from_fn(|| snapshots.try_recv().ok()));
        let mut attempt = 1;
        let outcome = loop {
            let outcome = save_snapshot(paths, &snapshot, SystemTime::now(), first_save_of_session);
            let failed_on_io = matches!(outcome, SaveOutcome::Failed(SaveFailed::Io { .. }));
            if !failed_on_io || attempt == SAVE_ATTEMPTS {
                break outcome;
            }
            attempt += 1;
            thread::sleep(SAVE_RETRY_PAUSE);
        };
        if matches!(outcome, SaveOutcome::Saved { .. }) {
            first_save_of_session = false;
        }
        outcomes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(outcome);
        if let Err(error) = poster.post_signal(SystemEvent::SettingsSaveFinished) {
            eprintln!("hexway: settings save report could not be posted: {error}");
        }
    }
}

/// The snapshot to save: the newest of `first` and those queued behind it. Each
/// snapshot holds the whole store, so an older one has nothing a newer lacks.
fn newest_snapshot(
    first: SaveSnapshot,
    queued: impl Iterator<Item = SaveSnapshot>,
) -> SaveSnapshot {
    queued.last().unwrap_or(first)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::newest_snapshot;
    use crate::config::SaveSnapshot;

    fn snapshot(revision: u64) -> SaveSnapshot {
        SaveSnapshot {
            revision,
            bytes: Vec::new(),
            lines: Vec::new(),
            baseline: None,
        }
    }

    #[test]
    fn the_newest_queued_snapshot_wins_and_a_lone_one_is_saved() {
        let queued = [snapshot(2), snapshot(3), snapshot(4)];
        assert_eq!(newest_snapshot(snapshot(1), queued.into_iter()).revision, 4);
        assert_eq!(newest_snapshot(snapshot(1), std::iter::empty()).revision, 1);
    }
}
