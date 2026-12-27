//! What Setup's worker and its window share: the step under way and how far
//! into it, a failure waiting on the person's answer, and how the run ended;
//! the answers the person gives; and the flags the window sets, a stop asked
//! for, the question about it still open and the window gone. The worker writes whole
//! values and wakes the window with a posted message; the window reads them
//! when it wakes, so a wake lost on the way loses nothing.

// -- Std Imports --
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

// -- Crate Imports --
use super::steps::{Answer, RunEnd};
use crate::platform::{WorkerMessage, WorkerPoster};
use crate::ui::{ProgressStep, RunFailure};

/// How often a wait for the person looks again.
const LOOK_AGAIN: Duration = Duration::from_millis(50);

/// The run as the worker last said it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct SetupWork {
    pub(super) step: Option<ProgressStep>,
    pub(super) fraction: f32,
    /// A failure the worker waits on an answer for.
    pub(super) failure: Option<RunFailure>,
    pub(super) end: Option<RunEnd>,
}

/// The worker's side of the channel to the window.
pub(super) struct WorkLink {
    pub(super) work: Arc<Mutex<SetupWork>>,
    pub(super) poster: WorkerPoster,
    pub(super) answers: Receiver<Answer>,
    /// The person asked to stop.
    pub(super) stop: Arc<AtomicBool>,
    /// The window is gone.
    pub(super) closed: Arc<AtomicBool>,
    /// The person is asked whether to stop, and has not answered.
    pub(super) asked: Arc<AtomicBool>,
}

/// Lock `work`, whatever a panicking holder left.
pub(super) fn work_of(work: &Mutex<SetupWork>) -> MutexGuard<'_, SetupWork> {
    work.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl WorkLink {
    /// Change the shared run with `change`, then wake the window.
    pub(super) fn say(&self, change: impl FnOnce(&mut SetupWork)) {
        change(&mut work_of(&self.work));
        let _ = self.poster.post(WorkerMessage { code: 0, payload: 0 });
    }

    pub(super) fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    pub(super) fn forget_stop(&self) {
        self.stop.store(false, Ordering::SeqCst);
    }

    pub(super) fn closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    /// Wait while the person is asked whether to stop.
    pub(super) fn wait_while_asked(&self) {
        while self.asked.load(Ordering::SeqCst) && !self.stopped() {
            std::thread::sleep(LOOK_AGAIN);
        }
    }

    /// Show `failure` and wait for the answer; a window gone gives up.
    pub(super) fn ask(&self, failure: RunFailure) -> Answer {
        self.say(|work| work.failure = Some(failure));
        let answer = self.answers.recv().unwrap_or(Answer::Stop);
        self.say(|work| work.failure = None);
        answer
    }
}
