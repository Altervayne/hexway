//! The writer of a side module's `settings.ini`, Hexpick's, Hexspan's or
//! Hexsnap's, one
//! per file and named for it: a thread that saves what the settings window
//! changed there, off the UI thread, apart from the writer of Hexway's own
//! file and with outcomes of its own. It debounces a burst of
//! snapshots as the settings writer does. The file's writer lock refuses at
//! once when another program holds it, so a save that finds it held waits a
//! moment and tries again, a few times, and a save still refused is told to
//! the UI thread in its outcome, which says so. A snapshot in hand is saved
//! before the thread ends; its owner waits for that until a deadline, then
//! leaves it to the process exit, which the save's rename makes safe: a cut
//! leaves the file as it was. Nothing here reads a personal path into a
//! message.

// -- Std Imports --
use std::sync::PoisonError;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

// -- Crate Imports --
use super::request_worker::{OutcomeQueue, STOP_DEADLINE, finish_thread_by};
use super::settings_writer::WriterCommand;
use super::settings_writer::writer_loop::{DEBOUNCE, write_until_stopped};
use super::workers::WorkerSpawnError;
use crate::config::{HexpickSave, SaveFailed, SaveSnapshot, SettingsPaths, SideFile, save_hexpick_snapshot};

/// How a save waits for the lock, and for a file another program holds on to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Waiting {
    pub(super) pause: Duration,
    pub(super) lock_attempts: u32,
    pub(super) io_attempts: u32,
    pub(super) io_pause: Duration,
}

impl Waiting {
    pub(super) const STANDARD: Waiting = Waiting {
        pause: Duration::from_millis(100),
        lock_attempts: 8,
        io_attempts: 3,
        io_pause: Duration::from_millis(400),
    };
}

/// The running writer. Dropping it stops it, which saves a held snapshot,
/// and joins the thread, or leaves it once the stop deadline passed.
pub(super) struct HexpickWriter {
    /// The module whose file it writes: `Hexspan`.
    module: &'static str,
    /// The thread's name, for what is said of it.
    name: String,
    commands: Sender<WriterCommand>,
    /// Receives one message as the thread's last act.
    done: Receiver<()>,
    thread: Option<JoinHandle<()>>,
}

impl HexpickWriter {
    /// Start the writer of the side `file` at `paths`. Each save's outcome is
    /// queued to `outcomes` and announced through `notify`.
    pub(super) fn spawn(
        file: SideFile,
        paths: SettingsPaths,
        outcomes: OutcomeQueue<HexpickSave>,
        notify: impl Fn() + Send + 'static,
    ) -> Result<HexpickWriter, WorkerSpawnError> {
        let (commands, receiver) = channel::<WriterCommand>();
        let (done_sender, done) = channel::<()>();
        let worker_name = format!("{}-writer", file.header);
        let thread = thread::Builder::new()
            .name(worker_name.clone())
            .spawn(move || {
                let mut first_save_of_session = true;
                let save = |snapshot: SaveSnapshot| {
                    let outcome = save_waiting(&paths, &snapshot, first_save_of_session, Waiting::STANDARD);
                    if matches!(outcome, HexpickSave::Saved { .. }) {
                        first_save_of_session = false;
                    }
                    outcomes.lock().unwrap_or_else(PoisonError::into_inner).push(outcome);
                    notify();
                };
                write_until_stopped(&receiver, DEBOUNCE, save, |_| {});
                let _ = done_sender.send(());
            })
            .map_err(|error| WorkerSpawnError::ThreadCreationFailed { worker_name: worker_name.clone(), reason: error.to_string() })?;
        Ok(HexpickWriter { module: file.folder, name: worker_name, commands, done, thread: Some(thread) })
    }

    /// Ask the writer to save what it holds and stop, without waiting.
    pub(super) fn signal_stop(&self) {
        let _ = self.commands.send(WriterCommand::Stop);
    }

    /// Wait for the writer until `deadline`, then join it, or leave it to the
    /// process exit and say so. Returns whether this call joined it.
    pub(super) fn finish_by(&mut self, deadline: Instant) -> bool {
        finish_thread_by(&self.name, &mut self.thread, &self.done, deadline)
    }

    /// Hand a snapshot to the writer. A newer one handed before this one is
    /// saved replaces it.
    pub(super) fn save(&self, snapshot: SaveSnapshot) {
        if self.commands.send(WriterCommand::Save(snapshot)).is_err() {
            eprintln!("hexway: the {} settings writer has stopped; its settings are not saved", self.module);
        }
    }

    /// A sender that can ask for a flush from anywhere, such as the
    /// session-end action.
    pub(super) fn command_sender(&self) -> Sender<WriterCommand> {
        self.commands.clone()
    }
}

impl Drop for HexpickWriter {
    fn drop(&mut self) {
        self.signal_stop();
        self.finish_by(Instant::now() + STOP_DEADLINE);
    }
}

/// Save once. The lock is tried again while another program holds it, and a
/// save that fails on I/O is tried again, as an editor or a scanner can hold
/// the file for a moment; what still fails is the outcome.
pub(super) fn save_waiting(
    paths: &SettingsPaths,
    snapshot: &SaveSnapshot,
    first_save_of_session: bool,
    waiting: Waiting,
) -> HexpickSave {
    let (mut lock_tries, mut io_tries) = (1, 1);
    loop {
        let outcome = save_hexpick_snapshot(paths, snapshot, SystemTime::now(), first_save_of_session);
        match &outcome {
            HexpickSave::Locked(_, refused) if refused.is_held() && lock_tries < waiting.lock_attempts => {
                lock_tries += 1;
                thread::sleep(waiting.pause);
            }
            HexpickSave::Failed(_, SaveFailed::Io { .. }) if io_tries < waiting.io_attempts => {
                io_tries += 1;
                thread::sleep(waiting.io_pause);
            }
            _ => return outcome,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HexpickWriter, Waiting, save_waiting};
    use crate::app::request_worker::{outcome_queue, take_outcomes};
    use crate::config::scratch::ScratchDirectory;
    use crate::config::{HEXPICK_FILE, HexpickKey, HexpickSave, HexpickSession, SettingsPaths, load_side_settings};
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{Duration, Instant};

    const QUICK: Waiting = Waiting {
        pause: Duration::from_millis(20),
        lock_attempts: 4,
        io_attempts: 1,
        io_pause: Duration::from_millis(1),
    };

    fn paths(scratch: &ScratchDirectory) -> SettingsPaths {
        SettingsPaths {
            settings_file: scratch.path.join("Roaming").join("Hexpick").join("settings.ini"),
            backup_directory: Some(scratch.path.join("Local").join("Hexpick").join("backups")),
        }
    }

    /// The snapshot of a new file that sets snapping off.
    fn snapshot(paths: &SettingsPaths) -> crate::config::SaveSnapshot {
        let (store, baseline) = load_side_settings(HEXPICK_FILE, Some(paths));
        let mut session = HexpickSession::new(store, baseline);
        session.commit(&[HexpickKey::Snap.operation("false")]).expect("applies").snapshot.expect("a snapshot")
    }

    fn hold_lock(paths: &SettingsPaths) -> std::fs::File {
        std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
        let mut name = paths.settings_file.as_os_str().to_owned();
        name.push(".lock");
        OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(name).expect("the lock opens")
    }

    #[test]
    fn a_save_that_finds_the_lock_held_says_so_and_a_lock_freed_in_time_lets_it_land() {
        let scratch = ScratchDirectory::new("hexpick_writer_lock");
        let paths = paths(&scratch);
        let held = hold_lock(&paths);
        let refused = save_waiting(&paths, &snapshot(&paths), true, QUICK);
        assert!(matches!(&refused, HexpickSave::Locked(1, reason) if reason.is_held()), "{refused:?}");
        assert!(!paths.settings_file.exists(), "nothing was written");
        let freed = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            drop(held);
        });
        // As many tries as a busy PC may need before the thread frees it.
        let patient = Waiting { lock_attempts: 1500, ..QUICK };
        let landed = save_waiting(&paths, &snapshot(&paths), true, patient);
        freed.join().unwrap();
        assert!(matches!(landed, HexpickSave::Saved { .. }), "{landed:?}");
        assert!(std::fs::read_to_string(&paths.settings_file).unwrap().contains("snap = false"));
    }

    #[test]
    fn a_screen_tools_save_lands_in_hexpicks_file_and_leaves_hexways_own_untouched() {
        let scratch = ScratchDirectory::new("hexpick_writer_apart");
        let paths = paths(&scratch);
        let hexway = scratch.path.join("Roaming").join("Hexway").join("settings.ini");
        std::fs::create_dir_all(hexway.parent().unwrap()).unwrap();
        let theirs = "[hexway]\r\nschema = 1\r\n[look]\r\nform = docked\r\n";
        std::fs::write(&hexway, theirs).unwrap();
        let landed = save_waiting(&paths, &snapshot(&paths), true, QUICK);
        assert!(matches!(landed, HexpickSave::Saved { .. }), "{landed:?}");
        assert_eq!(std::fs::read_to_string(&hexway).unwrap(), theirs, "Hexway's file is as it was");
        let ours = std::fs::read_to_string(&paths.settings_file).unwrap();
        assert!(ours.contains("[hexpick]") && ours.contains("snap = false") && !ours.contains("[hexway]"), "{ours:?}");
    }

    #[test]
    fn the_writer_queues_its_outcome_apart_and_announces_it() {
        let scratch = ScratchDirectory::new("hexpick_writer_thread");
        let paths = paths(&scratch);
        let outcomes = outcome_queue();
        let announced = Arc::new(AtomicU32::new(0));
        let counted = Arc::clone(&announced);
        let writer = HexpickWriter::spawn(HEXPICK_FILE, paths.clone(), Arc::clone(&outcomes), move || {
            counted.fetch_add(1, Ordering::SeqCst);
        })
        .expect("the thread starts");
        let thread = writer.thread.as_ref().map(|thread| thread.thread().name().map(str::to_owned));
        assert_eq!((writer.module, thread), ("Hexpick", Some(Some("hexpick-writer".to_owned()))), "named for its file");
        writer.save(snapshot(&paths));
        drop(writer);
        let saved = take_outcomes(&outcomes);
        assert!(matches!(saved[..], [HexpickSave::Saved { .. }]), "{saved:?}");
        assert_eq!(announced.load(Ordering::SeqCst), 1);
        assert!(paths.settings_file.exists());
    }

    #[test]
    fn a_stop_waits_for_a_save_only_until_its_deadline_and_the_save_still_ends_on_its_own() {
        let scratch = ScratchDirectory::new("hexpick_writer_deadline");
        let paths = paths(&scratch);
        let held = hold_lock(&paths);
        let outcomes = outcome_queue();
        let (said, heard) = std::sync::mpsc::channel();
        let mut writer = HexpickWriter::spawn(HEXPICK_FILE, paths.clone(), Arc::clone(&outcomes), move || {
            let _ = said.send(());
        })
        .expect("the thread starts");
        writer.save(snapshot(&paths));
        writer.signal_stop();
        // The lock stays held, so the save waits for it as long as it ever does.
        // Left to the process exit: had the wait run to the save's end, the
        // writer would have been joined. The bounds are generous, as the
        // suite runs in parallel under load.
        let started = Instant::now();
        assert!(!writer.finish_by(started + Duration::from_millis(50)), "left to the process exit");
        assert!(started.elapsed() < Duration::from_secs(5), "the stop waited {:?}", started.elapsed());
        let again = Instant::now();
        assert!(!writer.finish_by(again + Duration::from_secs(30)), "let go once, never waited for again");
        assert!(again.elapsed() < Duration::from_secs(5));
        heard.recv_timeout(Duration::from_secs(10)).expect("the save gives up on the lock and says so");
        let refused = take_outcomes(&outcomes);
        assert!(matches!(refused[..], [HexpickSave::Locked(..)]), "{refused:?}");
        assert!(!paths.settings_file.exists(), "nothing was written");
        drop(held);
    }
}
