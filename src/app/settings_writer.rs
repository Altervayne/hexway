//! The settings writer: a thread that saves `settings.ini` off the UI thread,
//! where a folder on a slow or redirected drive can block for seconds. A burst
//! of snapshots is debounced into one save: the writer saves the newest once
//! 500 ms pass with no newer one, or 2 s after the first unsaved one, so a long
//! burst still lands. A snapshot in hand is always saved before the thread
//! ends, on an explicit stop or a closed channel, and a flush saves it at once
//! and answers when done. Each outcome is queued for the UI thread and
//! announced with a signal the re-entrancy guard never drops. A save that fails
//! on I/O is tried again a few times, since an editor or a scanner can hold the
//! file for a moment. Its owner waits for the last save until a deadline,
//! then leaves it to the process exit, which the save's rename makes safe:
//! a cut leaves the file as it was. The loop that holds and merges
//! snapshots is `writer_loop`'s.

// Submodules.
pub(super) mod shelf_save;
pub(super) mod writer_loop;

// -- Std Imports --
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SendError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

// -- Crate Imports --
use super::request_worker::{OutcomeQueue, STOP_DEADLINE, finish_thread_by};
use super::workers::WorkerSpawnError;
use crate::config::{
    BackupPin, HistorySeen, KeptContent, ModuleSet, OpenTabs, QuietRecord, SaveOutcome, SaveSnapshot, SettingsPaths, ShelfChange, ShelfStore,
    keep_copy,
};
use crate::platform::{SystemEvent, WorkerPoster};
use shelf_save::{ShelfSave, TellShelf};
use writer_loop::{DEBOUNCE, save_with_retries, write_until_stopped};

/// How long a flush waits for its answer.
pub const FLUSH_TIMEOUT: Duration = Duration::from_secs(2);

// ############
// # Commands #
// ############

/// What the writer is told.
pub enum WriterCommand {
    Save(SaveSnapshot),
    /// Keep what a deleted or emptied `settings.ini` held as a pinned save
    /// point, now.
    KeepCopy(KeptContent),
    /// Save what is held now, then answer.
    FlushNow(Sender<()>),
    /// Trust these records (section name, fingerprint) in `trust.ini`, at once.
    Trust {
        path: PathBuf,
        trusted: Vec<(String, String)>,
    },
    /// Write the notice named here as dismissed in the `state.ini` at the path.
    Dismiss(PathBuf, String),
    /// Write Quiet mode's and Focus's ends as `[quiet]` in the `state.ini`
    /// at the path.
    Quiet(PathBuf, QuietRecord),
    /// Write the tab each panel shows as `[open_tabs]` in the `state.ini` at
    /// the path.
    OpenTabs(PathBuf, OpenTabs),
    /// Write when the history was last opened as `[history]` in the
    /// `state.ini` at the path.
    HistorySeen(PathBuf, HistorySeen),
    /// Write which modules are added as `[modules]` in the `state.ini` at
    /// the path.
    ModulesSeen(PathBuf, ModuleSet),
    /// Write whether the modules' list in Settings was left closed into the
    /// `state.ini` at the path.
    ModulesFold(PathBuf, bool),
    /// Write that the answer on updates given with the install made then is
    /// done with, as `[updates]` in the `state.ini` at the path.
    UpdatesAnswered(PathBuf, i64),
    /// Make a change to the shelf, if there is one, and save what waits.
    Shelf(ShelfSave),
    Stop,
}

// ###################
// # Settings writer #
// ###################

/// The running writer. Dropping it stops it, which saves a held snapshot, and
/// joins the thread, or leaves it once the stop deadline passed.
pub struct SettingsWriter {
    commands: Sender<WriterCommand>,
    /// Set by a stop: what is still queued waits for no file any more.
    stopping: Arc<AtomicBool>,
    /// Receives one message as the thread's last act.
    done: Receiver<()>,
    thread: Option<JoinHandle<()>>,
}

impl SettingsWriter {
    /// Start the writer for `paths`. Outcomes go to `outcomes`, announced to
    /// the host through `poster`.
    pub fn spawn(
        paths: SettingsPaths,
        poster: WorkerPoster,
        outcomes: OutcomeQueue<SaveOutcome>,
    ) -> Result<SettingsWriter, WorkerSpawnError> {
        let (commands, command_receiver) = channel::<WriterCommand>();
        let (done_sender, done) = channel::<()>();
        let thread = thread::Builder::new()
            .name("settings-writer".to_owned())
            .spawn(move || {
                let mut first_save_of_session = true;
                let save = |snapshot: SaveSnapshot| {
                    let outcome = save_with_retries(&paths, &snapshot, first_save_of_session);
                    if matches!(outcome, SaveOutcome::Saved { .. }) {
                        first_save_of_session = false;
                    }
                    outcomes
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .push(outcome);
                    if let Err(error) = poster.post_signal(SystemEvent::SettingsSaveFinished) {
                        eprintln!("hexway: settings save report could not be posted: {error}");
                    }
                };
                let keep = |kept: &KeptContent| {
                    let what = match kept.pin {
                        BackupPin::Removed => "removed",
                        _ => "emptied outside Hexway",
                    };
                    match keep_copy(&paths, &kept.bytes, kept.pin, SystemTime::now()) {
                        Ok(copy) => eprintln!(
                            "hexway: settings.ini was {what}; Start and settings were reset (a \
                             copy is in {})",
                            copy.display()
                        ),
                        Err(error) => eprintln!(
                            "hexway: settings.ini was {what} and no copy of it could be kept: \
                             {error}"
                        ),
                    }
                };
                write_until_stopped(&command_receiver, DEBOUNCE, save, keep);
                let _ = done_sender.send(());
            })
            .map_err(|error| WorkerSpawnError::ThreadCreationFailed {
                worker_name: "settings-writer".to_owned(),
                reason: error.to_string(),
            })?;
        Ok(SettingsWriter {
            commands,
            stopping: Arc::default(),
            done,
            thread: Some(thread),
        })
    }

    /// Ask the writer to save what it holds and stop, without waiting. An
    /// explicit stop: a sender clone held elsewhere keeps the channel open.
    pub fn signal_stop(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        let _ = self.commands.send(WriterCommand::Stop);
    }

    /// Wait for the writer until `deadline`, then join it, or leave it to the
    /// process exit and say so. Returns whether this call joined it.
    pub fn finish_by(&mut self, deadline: Instant) -> bool {
        finish_thread_by("settings-writer", &mut self.thread, &self.done, deadline)
    }

    /// Keep what a deleted or emptied `settings.ini` held, at once.
    pub fn keep_copy(&self, kept: KeptContent) {
        let _ = self.commands.send(WriterCommand::KeepCopy(kept));
    }

    /// Hand a snapshot to the writer. A newer one handed before this one is
    /// saved replaces it, carrying its pinned save points.
    pub fn save(&self, snapshot: SaveSnapshot) {
        if self.commands.send(WriterCommand::Save(snapshot)).is_err() {
            eprintln!("hexway: the settings writer has stopped; settings.ini is not saved");
        }
    }

    /// Trust `trusted` in the `trust.ini` at `path`.
    pub fn trust(&self, path: PathBuf, trusted: Vec<(String, String)>) {
        if self
            .commands
            .send(WriterCommand::Trust { path, trusted })
            .is_err()
        {
            eprintln!("hexway: the settings writer has stopped; trust.ini is not saved");
        }
    }

    /// Write `notice` as dismissed in the `state.ini` at `path`.
    pub fn dismiss(&self, path: PathBuf, notice: String) {
        let _ = self.commands.send(WriterCommand::Dismiss(path, notice));
    }

    /// A sender that can ask for a flush from anywhere, such as the session-end
    /// action.
    pub fn command_sender(&self) -> Sender<WriterCommand> {
        self.commands.clone()
    }
}

impl Drop for SettingsWriter {
    fn drop(&mut self) {
        self.signal_stop();
        self.finish_by(Instant::now() + STOP_DEADLINE);
    }
}

/// Ask the writer behind `commands` to save what it holds, and wait for the
/// answer up to `timeout`.
pub fn flush_writer(commands: &Sender<WriterCommand>, timeout: Duration) {
    let (reply, answer) = channel();
    if commands.send(WriterCommand::FlushNow(reply)).is_ok() {
        let _ = answer.recv_timeout(timeout);
    }
}

/// Make `change`, if there is one, to the shelf kept in `store` and save what
/// waits at once, by `writer` where one runs, and tell `told` what came of it.
pub fn change_shelf(writer: Option<&SettingsWriter>, store: Arc<Mutex<ShelfStore>>, change: Option<ShelfChange>, told: TellShelf) {
    let stopping = writer.map_or_else(Arc::default, |writer| Arc::clone(&writer.stopping));
    let command = WriterCommand::Shelf(ShelfSave { store, change, stopping, told });
    let unsent = match writer {
        Some(writer) => writer.commands.send(command).err().map(|SendError(command)| command),
        None => Some(command),
    };
    if let Some(WriterCommand::Shelf(save)) = unsent {
        save.run_alone();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::WriterCommand;
    use super::writer_loop::{Debounce, merge_snapshots, write_until_stopped};
    use crate::config::{BackupPin, SaveSnapshot};
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    fn snapshot(revision: u64) -> SaveSnapshot {
        SaveSnapshot {
            revision,
            bytes: Vec::new(),
            lines: Vec::new(),
            baseline: None,
            pins: Vec::new(),
        }
    }

    const SHORT: Debounce = Debounce {
        quiet: Duration::from_millis(60),
        cap: Duration::from_millis(200),
    };

    /// Run the loop on its own thread, returning the command sender and the
    /// revisions saved, in order.
    fn run(
        debounce: Debounce,
    ) -> (
        std::sync::mpsc::Sender<WriterCommand>,
        Arc<Mutex<Vec<u64>>>,
        std::thread::JoinHandle<()>,
    ) {
        let (sender, receiver) = channel();
        let saved = Arc::new(Mutex::new(Vec::new()));
        let recorder = Arc::clone(&saved);
        let thread = std::thread::spawn(move || {
            write_until_stopped(
                &receiver,
                debounce,
                |snapshot| recorder.lock().unwrap().push(snapshot.revision),
                |_| {},
            );
        });
        (sender, saved, thread)
    }

    #[test]
    fn the_deadline_is_quiet_after_the_newest_capped_after_the_first() {
        let start = Instant::now();
        let deadline = SHORT.deadline(start, start + Duration::from_millis(10));
        assert_eq!(deadline, start + Duration::from_millis(70));
        let capped = SHORT.deadline(start, start + Duration::from_millis(190));
        assert_eq!(capped, start + Duration::from_millis(200));
    }

    #[test]
    fn a_burst_saves_once_with_the_newest_snapshot() {
        let (sender, receiver) = channel();
        // The whole burst waits in the channel before the writer reads any of
        // it, so no quiet time can pass inside it.
        for revision in 1..=5 {
            sender
                .send(WriterCommand::Save(snapshot(revision)))
                .unwrap();
        }
        let (saved, saves) = channel();
        let thread = std::thread::spawn(move || {
            write_until_stopped(
                &receiver,
                SHORT,
                |snapshot| saved.send(snapshot.revision).unwrap(),
                |_| {},
            );
        });
        // The quiet time after the newest saves it, once; the wait is only a
        // ceiling for a writer that never saves.
        assert_eq!(saves.recv_timeout(Duration::from_secs(10)), Ok(5));
        sender.send(WriterCommand::Stop).unwrap();
        thread.join().unwrap();
        assert_eq!(saves.try_iter().collect::<Vec<_>>(), Vec::<u64>::new(), "nothing else was held");
    }

    #[test]
    fn a_stop_saves_the_held_snapshot_even_while_a_sender_clone_lives() {
        let slow = Debounce {
            quiet: Duration::from_secs(60),
            cap: Duration::from_secs(60),
        };
        let (sender, saved, thread) = run(slow);
        let clone = sender.clone();
        sender.send(WriterCommand::Save(snapshot(7))).unwrap();
        sender.send(WriterCommand::Stop).unwrap();
        thread.join().unwrap();
        assert_eq!(*saved.lock().unwrap(), [7]);
        drop(clone);
    }

    #[test]
    fn a_closed_channel_saves_the_held_snapshot() {
        let slow = Debounce {
            quiet: Duration::from_secs(60),
            cap: Duration::from_secs(60),
        };
        let (sender, saved, thread) = run(slow);
        sender.send(WriterCommand::Save(snapshot(3))).unwrap();
        drop(sender);
        thread.join().unwrap();
        assert_eq!(*saved.lock().unwrap(), [3]);
    }

    #[test]
    fn a_newer_snapshot_carries_every_pin_of_the_ones_it_replaced() {
        let mut older = snapshot(1);
        older.pins = vec![BackupPin::BeforeReset];
        let mut newer = snapshot(2);
        newer.pins = vec![BackupPin::LargeDelete];
        let merged = merge_snapshots(older, newer);
        assert_eq!(merged.revision, 2);
        assert_eq!(
            merged.pins,
            [BackupPin::LargeDelete, BackupPin::BeforeReset]
        );
    }

    #[test]
    fn a_flush_saves_at_once_and_answers() {
        let slow = Debounce {
            quiet: Duration::from_secs(60),
            cap: Duration::from_secs(60),
        };
        let (sender, saved, thread) = run(slow);
        sender.send(WriterCommand::Save(snapshot(4))).unwrap();
        super::flush_writer(&sender, Duration::from_secs(2));
        assert_eq!(*saved.lock().unwrap(), [4]);
        sender.send(WriterCommand::Stop).unwrap();
        thread.join().unwrap();
    }
}
