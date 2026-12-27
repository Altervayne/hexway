//! Background workers: joinable threads that sample off the UI thread on a fixed
//! interval and post their results back, with RAII stop-and-join so shutdown is
//! automatic on every exit path. Pure std: no windows-rs, no `unsafe`. A worker
//! body reaches the OS only through the safe `platform` accessors `app` hands it
//! inside the sampling closure, never touching a UI or render object itself.

// -- Std Imports --
use std::error::Error as StandardError;
use std::fmt::{self, Display, Formatter};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::quit_bound::StopBudget;
use super::request_worker::{STOP_DEADLINE, finish_thread_by};
use super::settings_writer::SettingsWriter;
use super::shelf_copies::ShelfCopier;
use super::state::{
    AgendaWorker, AppMenusWorker, AppsWorker, Arranger, IconCacheWorker, ImageryWorker, IndicatorsWorker, JumpLists, Launcher, MediaWorker,
    NetworkWorker, SetupIoWorker, SignInWorker, SoundWorker, WindowFactsWorker,
};
use super::update::UpdateWorker;
use crate::platform::FolderWatcher;

// ##########
// # Worker #
// ##########

/// A joinable background thread running a periodic sampling loop, stopped and
/// joined automatically on `Drop`. Both handles are held in an `Option` so `Drop`
/// can drop the stop sender strictly before joining the thread: the ordering
/// that makes shutdown prompt rather than waiting out a final period.
pub struct Worker {
    /// Dropped to signal the loop to stop: its `recv_timeout` then returns
    /// `Disconnected` and the loop breaks. An `Option` so `Drop` can take and
    /// drop it before the join, instead of leaving it alive until the whole
    /// struct is torn down (which would be after the join, deadlocking it).
    stop_sender: Option<Sender<()>>,
    /// The worker's name, for what is said of it.
    name: String,
    /// Receives one message as the thread's last act.
    done: Receiver<()>,
    /// The running thread, taken and joined in `Drop` once the sender is dropped.
    join_handle: Option<JoinHandle<()>>,
}

impl Worker {
    /// Spawn a worker that runs `sample_and_post` every `period`, named for
    /// diagnostics. The loop waits on a stop channel with `period` as the
    /// timeout, so a timeout is one tick and a disconnect (the stop sender
    /// dropped at shutdown) breaks the loop. The stop is observed at once, never
    /// after waiting out the current period the way a `sleep` + flag would.
    pub fn spawn(
        name: &str,
        period: Duration,
        mut sample_and_post: impl FnMut() + Send + 'static,
    ) -> Result<Worker, WorkerSpawnError> {
        let (stop_sender, stop_receiver) = channel::<()>();
        let (done_sender, done) = channel::<()>();

        let join_handle = thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                loop {
                    match stop_receiver.recv_timeout(period) {
                        // The interval elapsed with no stop: take one sample.
                        Err(RecvTimeoutError::Timeout) => sample_and_post(),
                        // The stop sender was dropped: shutdown requested, leave.
                        Err(RecvTimeoutError::Disconnected) => break,
                        // Nothing is ever sent on the channel (only its drop
                        // carries meaning), but a received value would mean stop.
                        Ok(()) => break,
                    }
                }
                let _ = done_sender.send(());
            })
            .map_err(|error| WorkerSpawnError::ThreadCreationFailed {
                worker_name: name.to_owned(),
                reason: error.to_string(),
            })?;

        Ok(Worker {
            stop_sender: Some(stop_sender),
            name: name.to_owned(),
            done,
            join_handle: Some(join_handle),
        })
    }

    /// Drop the stop sender, so the loop's `recv_timeout` returns
    /// `Disconnected` and the thread breaks out, without waiting.
    pub(in crate::app) fn signal_stop(&mut self) {
        drop(self.stop_sender.take());
    }

    /// Wait for the thread until `deadline`, then join it, or leave a sample
    /// still under way to the process exit. Returns whether it was joined.
    pub(in crate::app) fn finish_by(&mut self, deadline: Instant) -> bool {
        finish_thread_by(&self.name, &mut self.join_handle, &self.done, deadline)
    }
}

impl Drop for Worker {
    /// The stop sender goes first, before the join, rather than in
    /// field-declaration order after it, which would leave the join waiting
    /// on a thread still blocked in `recv_timeout`.
    fn drop(&mut self) {
        self.signal_stop();
        self.finish_by(Instant::now() + STOP_DEADLINE);
    }
}

// #####################
// # Worker supervisor #
// #####################

/// Owns the running workers, one named slot each, so a worker can be replaced
/// while the others run. Dropping it stops and joins each in turn, so whatever
/// holds the supervisor gets clean worker shutdown for free on every exit path,
/// including an error unwinding out of the run loop. Every worker posts only to
/// the host, which outlives the supervisor.
pub struct WorkerSupervisor {
    /// The system-metrics sampler, replaced when its interval changes.
    pub metrics: Option<Worker>,
    /// The watch on the settings folder.
    pub settings_watch: Option<FolderWatcher>,
    /// The thread that saves `settings.ini`, stopped with the request workers
    /// and waited for first.
    pub settings_writer: Option<SettingsWriter>,
    /// The launcher: every launch and path probe, off the UI thread.
    pub launcher: Option<Launcher>,
    /// The apps worker: the installed apps, enumerated off the UI thread.
    pub apps: Option<AppsWorker>,
    /// The imagery workers: two shell lanes for icons at exact sizes, and
    /// the reads of the account and the programs, off the UI thread.
    pub imagery: Option<ImageryWorker>,
    /// The icon cache: the icon pack on disk, read and saved off the UI
    /// thread. Its file can be thrown away, so a quit never waits on a save.
    pub icon_cache: Option<IconCacheWorker>,
    /// What app each window belongs to, read off the UI thread.
    pub window_facts: Option<WindowFactsWorker>,
    /// Other apps' jump lists, read off the UI thread, and the last of each.
    pub jump_lists: Option<JumpLists>,
    /// The menus of the program in front, from the first time a top bar shows
    /// them.
    pub app_menus: Option<AppMenusWorker>,
    /// Every request that acts on another process's window but activation.
    pub arranger: Option<Arranger>,
    /// A setup file being written or read, while the job runs.
    pub setup_io: Option<SetupIoWorker>,
    /// Start with Windows read or changed for Settings, while a job runs.
    pub sign_in: Option<SignInWorker>,
    /// The calendar files' reader, from the first time the agenda is wanted.
    pub agenda: Option<AgendaWorker>,
    /// The calendar files' folders, watched while a bar names the next event.
    pub agenda_watch: Vec<(PathBuf, FolderWatcher)>,
    /// Core Audio, the media sessions, and the network and radios, while a bar
    /// shows them.
    pub sound: Option<SoundWorker>,
    pub media: Option<MediaWorker>,
    pub network: Option<NetworkWorker>,
    /// The consent store, while a bar shows the status cluster.
    pub indicators: Option<IndicatorsWorker>,
    /// Copies files for the shelf, started with the first that needs it.
    pub shelf_copies: Option<ShelfCopier>,
    /// Asks for a newer Hexway, downloads its Setup and starts it.
    pub update: Option<UpdateWorker>,
}

impl WorkerSupervisor {
    pub fn new() -> WorkerSupervisor {
        WorkerSupervisor {
            metrics: None,
            settings_watch: None,
            settings_writer: None,
            launcher: None,
            apps: None,
            imagery: None,
            icon_cache: None,
            window_facts: None,
            jump_lists: None,
            app_menus: None,
            arranger: None,
            setup_io: None,
            sign_in: None,
            agenda: None,
            agenda_watch: Vec::new(),
            sound: None,
            media: None,
            network: None,
            indicators: None,
            shelf_copies: None,
            update: None,
        }
    }
}

impl Drop for WorkerSupervisor {
    /// Every worker is told to stop, then waited for against one shared
    /// deadline (`worker_stops`); one the state already stopped is not
    /// waited for again.
    fn drop(&mut self) {
        let mut budget = StopBudget::starting(Instant::now(), None);
        self.signal_stops();
        self.finish_by(&mut budget);
    }
}

// #########
// # Error #
// #########
//
// The worker layer's error enum. Spawning a background thread can fail if the OS
// refuses a new thread; that surfaces here with the worker's name and the
// underlying reason, without leaking any std thread type upward. Composes into
// the `app` error, and through it into `crate::Error`.

#[derive(Debug)]
pub enum WorkerSpawnError {
    ThreadCreationFailed { worker_name: String, reason: String },
}

impl Display for WorkerSpawnError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            WorkerSpawnError::ThreadCreationFailed {
                worker_name,
                reason,
            } => write!(
                formatter,
                "failed to spawn worker thread '{worker_name}': {reason}"
            ),
        }
    }
}

impl StandardError for WorkerSpawnError {}
