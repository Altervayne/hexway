//! The icon cache worker: one thread that owns the icon pack. It reads the
//! pack's index as it starts, off the UI thread, so the first frame never
//! waits on the disk; answers lookups, keeps what the shell lanes read, and
//! saves on its own schedule (`save_schedule`). Before a save it answers
//! every lookup already waiting, so none waits behind the disk. A stop, at
//! quit or as the session ends, is never followed by a save: the pack can
//! be thrown away, and what a stop cuts short is read from the sources at
//! the next start. The UI thread asks through a link the imagery workers
//! hold, and the supervisor stops the thread.

// -- Std Imports --
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant, SystemTime};

// -- Crate Imports --
use super::cache_keeper::{CacheAnswer, CacheInput, CacheKeeper, ThemeReader};
use crate::app::loop_worker::{Batch, LoopInput, LoopWorker, next_batch};
use crate::app::request_worker::{OutcomeQueue, outcome_queue, take_outcomes};
use crate::app::workers::WorkerSpawnError;
use crate::config::{PackEnvironment, day_number};
use crate::platform::apps_use_light_theme;

/// The worker's thread name.
const CACHE_NAME: &str = "icon-cache";

/// The running icon cache worker, as the supervisor holds it.
pub(in crate::app) struct IconCacheWorker {
    worker: LoopWorker<CacheInput>,
    /// Set as the worker is told to stop: a save not yet begun never runs.
    stopping: Arc<AtomicBool>,
}

impl IconCacheWorker {
    /// Tell the worker to stop, without waiting. It saves nothing after.
    pub(in crate::app) fn signal_stop(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        self.worker.signal_stop();
    }

    /// Wait for the worker until `deadline`. A save already under way as
    /// the stop came may finish within it; one still running at the
    /// deadline is left to the process exit, its rename not yet run, so
    /// the old pack stands.
    pub(in crate::app) fn finish_by(&mut self, deadline: Instant) -> bool {
        self.worker.finish_by(deadline)
    }

    /// What stops the worker as the session ends: it holds no handler
    /// state and never waits on the disk.
    pub(in crate::app::state) fn session_end_stop(&self) -> impl Fn() + 'static {
        let (stopping, inputs) = (Arc::clone(&self.stopping), self.worker.sender());
        move || {
            stopping.store(true, Ordering::SeqCst);
            let _ = inputs.send(LoopInput::Stop);
        }
    }
}

/// What the imagery workers hold of the icon cache: where to ask, where its
/// answers wait, and whether its thread has ended.
pub(in crate::app::state) struct CacheLink {
    pub(super) inputs: Sender<LoopInput<CacheInput>>,
    pub(super) answers: OutcomeQueue<CacheAnswer>,
    pub(super) ended: Arc<AtomicBool>,
}

impl CacheLink {
    /// Hand the worker `input`. Returns false when it has ended.
    pub(in crate::app::state) fn send(&self, input: CacheInput) -> bool {
        !self.has_ended() && self.inputs.send(LoopInput::Work(input)).is_ok()
    }

    /// Every answer that came, oldest first.
    pub(in crate::app::state) fn take(&self) -> Vec<CacheAnswer> {
        take_outcomes(&self.answers)
    }

    /// Whether the worker's thread has ended, so no answer comes again.
    pub(in crate::app::state) fn has_ended(&self) -> bool {
        self.ended.load(Ordering::SeqCst)
    }
}

/// What the worker reads of the world: the time, and the apps' theme.
pub(in crate::app::state) struct CacheSenses {
    pub(in crate::app::state) now: Box<dyn Fn() -> Instant + Send>,
    pub(in crate::app::state) light_theme: ThemeReader,
}

impl CacheSenses {
    /// The system's clock and the apps' theme setting.
    pub(in crate::app::state) fn system() -> CacheSenses {
        CacheSenses { now: Box::new(Instant::now), light_theme: Box::new(apps_use_light_theme) }
    }
}

/// Set as the worker's body ends, and wakes the UI thread when it ends in a
/// panic, so the lookups still waiting go to the shell lanes.
struct EndMark<Notify: Fn()> {
    ended: Arc<AtomicBool>,
    notify: Notify,
}

impl<Notify: Fn()> Drop for EndMark<Notify> {
    fn drop(&mut self) {
        self.ended.store(true, Ordering::SeqCst);
        if std::thread::panicking() {
            (self.notify)();
        }
    }
}

/// What the worker does after a batch.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Next {
    /// Wait for the next input, at most this long when given.
    Wait(Option<Duration>),
    Stop,
}

/// Serve `batch` at `now` on `today`, handing its answers to `deliver`.
/// When a save is due, what arrived meanwhile on `receiver` is served
/// first, until nothing waits; then the save runs, unless `stopping`.
pub(super) fn serve_batch(
    keeper: &mut CacheKeeper,
    mut batch: Batch<CacheInput>,
    receiver: &Receiver<LoopInput<CacheInput>>,
    (now, today): (Instant, u32),
    stopping: &AtomicBool,
    deliver: &mut dyn FnMut(Vec<CacheAnswer>),
) -> Next {
    loop {
        if batch.stop || stopping.load(Ordering::SeqCst) {
            return Next::Stop;
        }
        if !batch.inputs.is_empty() {
            let answers = keeper.serve(batch.inputs, now, today);
            if !answers.is_empty() {
                deliver(answers);
            }
        }
        if !keeper.save_due(now) {
            return Next::Wait(keeper.wait(now));
        }
        batch = next_batch(receiver, Some(Duration::ZERO));
        if batch.inputs.is_empty() && !batch.stop && !stopping.load(Ordering::SeqCst) {
            return Next::Wait(keeper.save_if_due(now, today));
        }
    }
}

/// Start the worker on the pack at `path`, for icons drawn under
/// `environment`, reading the world through `senses` and calling `notify`
/// after each batch of answers.
pub(in crate::app::state) fn spawn_icon_cache(
    path: PathBuf,
    environment: PackEnvironment,
    senses: CacheSenses,
    notify: impl Fn() + Clone + Send + 'static,
) -> Result<(IconCacheWorker, CacheLink), WorkerSpawnError> {
    let answers = outcome_queue();
    let (ended, stopping) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let (queue, mark, stop) = (Arc::clone(&answers), Arc::clone(&ended), Arc::clone(&stopping));
    let worker = LoopWorker::spawn(CACHE_NAME, move |receiver, _callbacks| {
        let _end = EndMark { ended: mark, notify: notify.clone() };
        let CacheSenses { now, light_theme } = senses;
        let mut keeper = CacheKeeper::open(path, environment, light_theme);
        let mut deliver = |found: Vec<CacheAnswer>| {
            queue.lock().unwrap_or_else(std::sync::PoisonError::into_inner).extend(found);
            notify();
        };
        let mut wait = None;
        loop {
            let batch = next_batch(&receiver, wait);
            let moment = (now(), day_number(SystemTime::now()));
            match serve_batch(&mut keeper, batch, &receiver, moment, &stop, &mut deliver) {
                Next::Wait(next) => wait = next,
                Next::Stop => return,
            }
        }
    })?;
    let link = CacheLink { inputs: worker.sender(), answers, ended };
    Ok((IconCacheWorker { worker, stopping }, link))
}
