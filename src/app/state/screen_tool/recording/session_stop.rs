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
    wait_all_by(stops, limit, &mut Instant::now)
}

/// `wait_all`, the time read from `now`: each stop waits only what is left
/// of the one bound.
fn wait_all_by(stops: &[SessionStop], limit: Duration, now: &mut dyn FnMut() -> Instant) -> bool {
    let deadline = now() + limit;
    stops.iter().all(|stop| stop.wait(deadline.saturating_duration_since(now())))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DoneLatch, SessionStop, raise_all, wait_all, wait_all_by};
    use crate::platform::RecordingStop;
    use std::sync::Arc;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    /// Long enough never to pass in a test: only a hang would reach it.
    const HANG_GUARD: Duration = Duration::from_secs(60);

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
        let_go.done.set();
        assert!(wait_all(&stops, HANG_GUARD), "both done: no wait at all");
    }

    #[test]
    fn the_bound_is_shared_so_a_recorder_after_the_deadline_is_not_waited_for() {
        let (done, owing) = (stop(), stop());
        done.done.set();
        // The clock reads the start, then the deadline itself for the one
        // still owing its file: what is left of the bound for it is nothing.
        let start = Instant::now();
        let mut reads = std::iter::once(start).chain(std::iter::repeat(start + HANG_GUARD));
        let mut now = || reads.next().unwrap_or(start);
        assert!(!wait_all_by(&[done, owing.clone()], HANG_GUARD, &mut now), "one still owes its file");
        owing.done.set();
        let mut never = || start;
        assert!(wait_all_by(&[owing], HANG_GUARD, &mut never), "done once it is set");
    }

    #[test]
    fn the_wait_ends_when_the_thread_is_done_and_done_stays_done() {
        let latch = Arc::new(DoneLatch::default());
        assert!(!latch.wait(Duration::ZERO), "not done");
        let setter = Arc::clone(&latch);
        let thread = std::thread::spawn(move || setter.set());
        assert!(latch.wait(HANG_GUARD), "done");
        thread.join().expect("the setter ends");
        assert!(latch.wait(Duration::ZERO), "done stays done");
    }
}
