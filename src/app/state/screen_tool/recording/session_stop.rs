//! A recording at the session's end. Windows may end the process soon after
//! it answers `WM_ENDSESSION`, so the host's session-end actions, which
//! borrow no handler state, carry what the recordings need: the first raises
//! the stop of every recorder still owing its file (the one shown, and any
//! let go to finish alone), so the files finish while the other actions
//! run, and the last waits a bounded time, together, for their threads to
//! be done. A recorder done already is dropped from the list as the next
//! one registers.

// -- Std Imports --
use std::cell::RefCell;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::RecordingControls;
use crate::app::session_end::SessionEndWork;
use crate::platform::{RecordingStop, set_session_end_action};

/// How long the session's end waits for a recording's file.
pub(super) const SESSION_END_WAIT: Duration = Duration::from_secs(2);

/// Set once by the recording thread as its last act, after its apartment.
#[derive(Debug, Default)]
pub(super) struct DoneLatch {
    done: Mutex<bool>,
    changed: Condvar,
}

impl DoneLatch {
    /// The thread is done.
    pub(super) fn set(&self) {
        *self.done.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.changed.notify_all();
    }

    /// Wait until the thread is done or `limit` passed; whether it is done.
    pub(super) fn wait(&self, limit: Duration) -> bool {
        let deadline = Instant::now() + limit;
        let mut done = self.done.lock().unwrap_or_else(PoisonError::into_inner);
        while !*done {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            done = self.changed.wait_timeout(done, left).unwrap_or_else(PoisonError::into_inner).0;
        }
        true
    }
}

/// What the session's end holds of one recording: its controls, its stop,
/// and its thread's end.
#[derive(Clone)]
pub(super) struct SessionStop {
    pub(super) controls: Arc<RecordingControls>,
    pub(super) stop: RecordingStop,
    pub(super) done: Arc<DoneLatch>,
}

impl SessionStop {
    /// Ask the recording to stop and finish its file, without waiting.
    pub(super) fn raise(&self) {
        self.controls.stop.store(true, Ordering::SeqCst);
        self.stop.raise();
    }

    /// Wait up to `limit` for its thread; whether it is done.
    pub(super) fn wait(&self, limit: Duration) -> bool {
        self.done.wait(limit)
    }

    /// Have the session's end stop this recording first and wait for its
    /// file last, beside every recorder still owing one.
    pub(super) fn register(self) {
        OWED.with_borrow_mut(|owed| {
            owed.retain(|stop| !stop.wait(Duration::ZERO));
            owed.push(self);
        });
        set_session_end_action(SessionEndWork::StopRecording.rank(), || OWED.with_borrow(|owed| raise_all(owed)));
        set_session_end_action(SessionEndWork::AwaitRecording.rank(), || {
            if !OWED.with_borrow(|owed| wait_all(owed, SESSION_END_WAIT)) {
                eprintln!("hexway: a recording's file did not finish before the session ended; it plays to its last part");
            }
        });
    }
}

thread_local! {
    /// The recorders registered at the session's end, on the UI thread.
    static OWED: RefCell<Vec<SessionStop>> = const { RefCell::new(Vec::new()) };
}

/// Ask every one of `stops` to stop, without waiting.
pub(super) fn raise_all(stops: &[SessionStop]) {
    stops.iter().for_each(SessionStop::raise);
}

/// Wait for every one of `stops` until `limit` passed, together; whether all
/// are done.
pub(super) fn wait_all(stops: &[SessionStop], limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    stops.iter().all(|stop| stop.wait(deadline.saturating_duration_since(Instant::now())))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DoneLatch, SessionStop, raise_all, wait_all};
    use crate::platform::RecordingStop;
    use std::sync::Arc;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    fn stop() -> SessionStop {
        let stop = RecordingStop::new().expect("an event");
        SessionStop { controls: Arc::default(), stop, done: Arc::default() }
    }

    #[test]
    fn the_session_s_end_stops_every_recorder_owing_a_file_and_waits_for_them_all() {
        let (shown, let_go) = (stop(), stop());
        let stops = [shown.clone(), let_go.clone()];
        raise_all(&stops);
        for each in &stops {
            assert!(each.controls.stop.load(Ordering::SeqCst) && each.stop.is_raised());
            assert!(!each.controls.discard.load(Ordering::SeqCst), "stopped, never discarded");
        }
        shown.done.set();
        let started = Instant::now();
        assert!(!wait_all(&stops, Duration::from_millis(60)), "one still owes its file");
        assert!(started.elapsed() < Duration::from_millis(500), "the bound is shared, not one each");
        let_go.done.set();
        assert!(wait_all(&stops, Duration::from_millis(60)));
    }

    #[test]
    fn the_wait_ends_when_the_thread_is_done_and_gives_up_at_its_limit() {
        let latch = Arc::new(DoneLatch::default());
        let started = Instant::now();
        assert!(!latch.wait(Duration::from_millis(50)), "not done");
        assert!(started.elapsed() >= Duration::from_millis(50));
        let setter = Arc::clone(&latch);
        let thread = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            setter.set();
        });
        assert!(latch.wait(Duration::from_secs(5)), "done before the limit");
        thread.join().expect("the setter ends");
        let again = Instant::now();
        assert!(latch.wait(Duration::from_secs(5)) && again.elapsed() < Duration::from_millis(100), "done stays done");
    }
}
