//! Background workers: joinable threads that sample off the UI thread on a fixed
//! interval and post their results back, with RAII stop-and-join so shutdown is
//! automatic on every exit path. Pure std: no windows-rs, no `unsafe`. A worker
//! body reaches the OS only through the safe `platform` accessors `app` hands it
//! inside the sampling closure, never touching a UI or render object itself.

// -- Std Imports --
use std::error::Error as StandardError;
use std::fmt::{self, Display, Formatter};
use std::path::PathBuf;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::Duration;

// -- Crate Imports --
use super::request_worker::STOP_DEADLINE;
use super::settings_writer::SettingsWriter;
use super::state::{
    AgendaWorker, AppsWorker, Arranger, ImageryWorker, IndicatorsWorker, JumpLists, Launcher, MediaWorker,
    NetworkWorker, SetupIoWorker, SignInWorker, SoundWorker, WindowFactsWorker,
};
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
            })
            .map_err(|error| WorkerSpawnError::ThreadCreationFailed {
                worker_name: name.to_owned(),
                reason: error.to_string(),
            })?;

        Ok(Worker {
            stop_sender: Some(stop_sender),
            join_handle: Some(join_handle),
        })
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // Drop the stop sender first so the loop's `recv_timeout` returns
        // `Disconnected` and the thread breaks out; `take` forces that drop to
        // happen here, before the join below, rather than in field-declaration
        // order after this block, which would leave the join waiting on a thread
        // still blocked in `recv_timeout`.
        drop(self.stop_sender.take());
        // Then join, so the thread has fully finished before the worker is gone.
        // A panicked worker's join error is ignored: shutdown proceeds regardless.
        if let Some(join_handle) = self.join_handle.take() {
            let _ = join_handle.join();
        }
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
    /// The thread that saves `settings.ini`. Dropped after the watch, so a save
    /// in progress finishes before the app goes.
    pub settings_writer: Option<SettingsWriter>,
    /// The launcher: every launch and path probe, off the UI thread.
    pub launcher: Option<Launcher>,
    /// The apps worker: the installed apps, enumerated off the UI thread.
    pub apps: Option<AppsWorker>,
    /// The imagery worker: icons at exact sizes, off the UI thread.
    pub imagery: Option<ImageryWorker>,
    /// What app each window belongs to, read off the UI thread.
    pub window_facts: Option<WindowFactsWorker>,
    /// Other apps' jump lists, read off the UI thread, and the last of each.
    pub jump_lists: Option<JumpLists>,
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
            window_facts: None,
            jump_lists: None,
            arranger: None,
            setup_io: None,
            sign_in: None,
            agenda: None,
            agenda_watch: Vec::new(),
            sound: None,
            media: None,
            network: None,
            indicators: None,
        }
    }
}

impl Drop for WorkerSupervisor {
    /// Signal every request worker first, then wait for them against one shared
    /// deadline: a launch held by an unanswered elevation prompt or a hung shell
    /// handler delays exit by at most the deadline, never forever. The other
    /// workers join as their fields drop, each bounded by a period or a save.
    fn drop(&mut self) {
        let deadline = std::time::Instant::now() + STOP_DEADLINE;
        if let Some(launcher) = &self.launcher {
            launcher.worker.signal_stop();
        }
        if let Some(apps) = &self.apps {
            apps.worker.signal_stop();
        }
        if let Some(imagery) = &self.imagery {
            imagery.worker.signal_stop();
        }
        if let Some(window_facts) = &self.window_facts {
            window_facts.worker.signal_stop();
        }
        if let Some(jump_lists) = &self.jump_lists {
            jump_lists.worker.signal_stop();
        }
        if let Some(arranger) = &self.arranger {
            arranger.worker.signal_stop();
        }
        if let Some(setup_io) = &self.setup_io {
            setup_io.worker.signal_stop();
        }
        if let Some(sign_in) = &self.sign_in {
            sign_in.worker.signal_stop();
        }
        if let Some(agenda) = &self.agenda {
            agenda.worker.signal_stop();
        }
        if let Some(sound) = &self.sound {
            sound.signal_stop();
        }
        if let Some(network) = &self.network {
            network.signal_stop();
        }
        if let Some(media) = &self.media {
            media.signal_stop();
        }
        if let Some(indicators) = &self.indicators {
            indicators.signal_stop();
        }
        if let Some(launcher) = &mut self.launcher {
            launcher.worker.finish_by(deadline);
        }
        if let Some(apps) = &mut self.apps {
            apps.worker.finish_by(deadline);
        }
        if let Some(imagery) = &mut self.imagery {
            imagery.worker.finish_by(deadline);
        }
        if let Some(window_facts) = &mut self.window_facts {
            window_facts.worker.finish_by(deadline);
        }
        if let Some(jump_lists) = &mut self.jump_lists {
            jump_lists.worker.finish_by(deadline);
        }
        if let Some(arranger) = &mut self.arranger {
            arranger.worker.finish_by(deadline);
        }
        if let Some(setup_io) = &mut self.setup_io {
            setup_io.worker.finish_by(deadline);
        }
        if let Some(sign_in) = &mut self.sign_in {
            sign_in.worker.finish_by(deadline);
        }
        if let Some(agenda) = &mut self.agenda {
            agenda.worker.finish_by(deadline);
        }
        if let Some(sound) = &mut self.sound {
            sound.finish_by(deadline);
        }
        if let Some(network) = &mut self.network {
            network.finish_by(deadline);
        }
        if let Some(media) = &mut self.media {
            media.finish_by(deadline);
        }
        if let Some(indicators) = &mut self.indicators {
            indicators.finish_by(deadline);
        }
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
