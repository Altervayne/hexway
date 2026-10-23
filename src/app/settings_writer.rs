//! The settings writer: a thread that saves `settings.ini` off the UI thread,
//! where a folder on a slow or redirected drive can block for seconds. A burst
//! of snapshots is debounced into one save: the writer saves the newest once
//! 500 ms pass with no newer one, or 2 s after the first unsaved one, so a long
//! burst still lands. A snapshot in hand is always saved before the thread
//! ends, on an explicit stop or a closed channel, and a flush saves it at once
//! and answers when done. Each outcome is queued for the UI thread and
//! announced with a signal the re-entrancy guard never drops. A save that fails
//! on I/O is tried again a few times, since an editor or a scanner can hold the
//! file for a moment.

// -- Std Imports --
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

// -- Crate Imports --
use super::request_worker::OutcomeQueue;
use super::workers::WorkerSpawnError;
use crate::config::{
    BackupPin, KeptContent, OpenTabs, QuietRecord, SaveFailed, SaveOutcome, SaveSnapshot, SettingsPaths,
    keep_copy, save_dismissed, save_open_tabs, save_quiet, save_snapshot, save_trust,
};
use crate::platform::{SystemEvent, WorkerPoster};

/// How many times a save is attempted when it fails on I/O, and the pause
/// between attempts.
const SAVE_ATTEMPTS: u32 = 3;
const SAVE_RETRY_PAUSE: Duration = Duration::from_millis(400);

/// The debounce: quiet time before a save, and the longest a snapshot waits.
const DEBOUNCE: Debounce = Debounce {
    quiet: Duration::from_millis(500),
    cap: Duration::from_secs(2),
};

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
    Stop,
}

/// When a held snapshot is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Debounce {
    quiet: Duration,
    cap: Duration,
}

impl Debounce {
    /// The save is due `quiet` after the newest snapshot, and never later than
    /// `cap` after the first one the save will carry.
    fn deadline(self, first_received: Instant, last_received: Instant) -> Instant {
        (last_received + self.quiet).min(first_received + self.cap)
    }
}

// ###################
// # Settings writer #
// ###################

/// The running writer. Dropping it stops it, which saves a held snapshot, and
/// joins the thread.
pub struct SettingsWriter {
    commands: Sender<WriterCommand>,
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
            })
            .map_err(|error| WorkerSpawnError::ThreadCreationFailed {
                worker_name: "settings-writer".to_owned(),
                reason: error.to_string(),
            })?;
        Ok(SettingsWriter {
            commands,
            thread: Some(thread),
        })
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
        // An explicit stop: a sender clone held elsewhere would keep the
        // channel open, and a join waiting for it to close would never return.
        let _ = self.commands.send(WriterCommand::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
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

/// The writer loop: hold the newest snapshot until it is due, a flush asks for
/// it, or the writer stops; a held snapshot is saved before the loop ends.
fn write_until_stopped(
    commands: &Receiver<WriterCommand>,
    debounce: Debounce,
    mut save: impl FnMut(SaveSnapshot),
    keep: impl Fn(&KeptContent),
) {
    let mut held: Option<(SaveSnapshot, Instant, Instant)> = None;
    loop {
        let command = match &held {
            None => commands.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some((_, first, last)) => {
                let due = debounce.deadline(*first, *last);
                commands.recv_timeout(due.saturating_duration_since(Instant::now()))
            }
        };
        match command {
            Ok(WriterCommand::Save(snapshot)) => {
                let now = Instant::now();
                held = Some(match held.take() {
                    Some((older, first, _)) => (merge_snapshots(older, snapshot), first, now),
                    None => (snapshot, now, now),
                });
            }
            Ok(WriterCommand::KeepCopy(kept)) => keep(&kept),
            Ok(WriterCommand::Dismiss(path, notice)) => {
                if let Err(error) = save_dismissed(&path, &notice) {
                    eprintln!("hexway: state.ini was not saved ({error}); the notice may show again");
                }
            }
            Ok(WriterCommand::Quiet(path, record)) => save_quiet(&path, &record).unwrap_or_else(|error| {
                eprintln!("hexway: state.ini was not saved ({error}); Quiet mode and Focus end with this run");
            }),
            Ok(WriterCommand::OpenTabs(path, open)) => save_open_tabs(&path, &open).unwrap_or_else(|error| {
                eprintln!("hexway: state.ini was not saved ({error}); each tab panel shows its first tab next time");
            }),
            Ok(WriterCommand::Trust { path, trusted }) => save_trust(&path, &trusted).unwrap_or_else(|error| {
                eprintln!("hexway: trust.ini was not saved ({error}); what you trusted holds until Hexway restarts");
            }),
            Ok(WriterCommand::FlushNow(reply)) => {
                if let Some((snapshot, _, _)) = held.take() {
                    save(snapshot);
                }
                let _ = reply.send(());
            }
            Err(RecvTimeoutError::Timeout) => {
                if let Some((snapshot, _, _)) = held.take() {
                    save(snapshot);
                }
            }
            Ok(WriterCommand::Stop) | Err(RecvTimeoutError::Disconnected) => {
                if let Some((snapshot, _, _)) = held.take() {
                    save(snapshot);
                }
                return;
            }
        }
    }
}

/// The snapshot that replaces `older` in the writer: the newer one, carrying
/// every pinned save point either asked for, so a skipped snapshot never
/// takes its backup with it.
fn merge_snapshots(older: SaveSnapshot, mut newer: SaveSnapshot) -> SaveSnapshot {
    for pin in older.pins {
        if !newer.pins.contains(&pin) {
            newer.pins.push(pin);
        }
    }
    newer
}

/// Save once, trying again a few times when the save fails on I/O.
fn save_with_retries(
    paths: &SettingsPaths,
    snapshot: &SaveSnapshot,
    first_save_of_session: bool,
) -> SaveOutcome {
    let mut attempt = 1;
    loop {
        let outcome = save_snapshot(paths, snapshot, SystemTime::now(), first_save_of_session);
        let failed_on_io = matches!(outcome, SaveOutcome::Failed(SaveFailed::Io { .. }));
        if !failed_on_io || attempt == SAVE_ATTEMPTS {
            return outcome;
        }
        attempt += 1;
        thread::sleep(SAVE_RETRY_PAUSE);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Debounce, WriterCommand, merge_snapshots, write_until_stopped};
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
