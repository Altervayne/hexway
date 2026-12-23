//! What the UI thread and one hook share: the word the hook works from, the
//! queue it fills and the window it wakes. Each hook's thread keeps its own,
//! so its callback reaches it without a lock.

// -- Std Imports --
use std::cell::OnceCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

// -- Crate Imports --
use super::hook_thread::{HookJob, HookThread};
use super::queue::HeardQueue;
use super::{RingHeard, RingInput};
use crate::platform::milliseconds_since_boot;
use crate::platform::system_event::SystemEvent;
use crate::platform::worker_wakeup::WorkerPoster;

/// The signal that wakes the host once something was heard: it then takes
/// both hooks' queues.
pub(super) const HEARD: SystemEvent = SystemEvent::RingInput;

pub(super) struct Shared {
    order: AtomicU32,
    heard: HeardQueue,
    poster: WorkerPoster,
}

thread_local! {
    /// What the hook on this thread works for.
    static SHARED: OnceCell<Arc<Shared>> = const { OnceCell::new() };
}

impl Shared {
    pub(super) fn new(poster: WorkerPoster) -> Arc<Shared> {
        Arc::new(Shared { order: AtomicU32::new(0), heard: HeardQueue::default(), poster })
    }

    pub(super) fn set_order(&self, word: u32) {
        self.order.store(word, Ordering::SeqCst);
    }

    pub(super) fn order(&self) -> u32 {
        self.order.load(Ordering::SeqCst)
    }

    /// Whether the UI has left what was heard waiting for too long. Only the
    /// hook's thread asks.
    pub(super) fn stalled(&self, now: u64) -> bool {
        self.heard.stalled(now)
    }

    /// Leave `input` in the queue and wake the UI thread, waiting for
    /// neither. Only the hook's thread calls this.
    pub(super) fn say(&self, now: u64, input: RingInput) {
        self.heard.note(now, input);
        // A failed wake leaves the entry waiting: the stall rule sees it.
        let _ = self.poster.post_signal(HEARD);
    }

    /// Everything heard since the last take. Only the UI thread calls this.
    pub(super) fn take(&self) -> Vec<RingHeard> {
        self.heard.take()
    }

    /// Have `thread` run for this: taken up again, or started as `job` when
    /// none runs. Returns whether one runs now.
    pub(super) fn keep_running(self: &Arc<Shared>, thread: &mut Option<HookThread>, job: HookJob) -> bool {
        if thread.as_ref().is_some_and(HookThread::resume) {
            return true;
        }
        let shared = Arc::clone(self);
        *thread = HookThread::start(job, move || {
            SHARED.with(|cell| {
                cell.get_or_init(|| shared);
            });
        });
        thread.is_some()
    }
}

/// Run `run` with what the hook on this thread works for.
pub(super) fn with_shared(run: impl FnOnce(&Shared)) {
    SHARED.with(|cell| {
        if let Some(shared) = cell.get() {
            run(shared);
        }
    });
}

/// Say that the hook on this thread could not be installed or put back.
pub(super) fn say_unheard() {
    with_shared(|shared| shared.say(milliseconds_since_boot(), RingInput::Unheard));
}
