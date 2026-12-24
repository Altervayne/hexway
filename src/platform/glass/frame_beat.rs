//! A beat for each frame the desktop composes, for the motions two
//! compositors show together: whoever moves them sets both right after a
//! frame has landed, with a whole frame's time before the next. A thread of
//! its own waits on the compositor and signals the host, one signal at a
//! time, and is parked while nothing moves.

// -- Std Imports --
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::platform::bounded_join::{WATCH_STOP_LIMIT, join_by};
use crate::platform::capture::flush_composition;
use crate::platform::system_event::SystemEvent;
use crate::platform::worker_wakeup::WorkerPoster;

/// The wait in place of a frame when the compositor does not answer.
const FRAME_STAND_IN: Duration = Duration::from_millis(16);

/// No screen composes faster: an answer sooner than this waited on nothing.
const SHORTEST_FRAME: Duration = Duration::from_millis(1);

/// What the thread is asked.
#[derive(Default)]
struct Asked {
    /// Until when it beats; `None` parks it.
    until: Option<Instant>,
    stop: bool,
}

#[derive(Default)]
struct Shared {
    asked: Mutex<Asked>,
    changed: Condvar,
    /// A beat was signalled and not heard yet.
    waiting: AtomicBool,
}

impl Shared {
    fn asked(&self) -> MutexGuard<'_, Asked> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn beat_until(&self, end: Instant) {
        let mut asked = self.asked();
        asked.until = Some(asked.until.map_or(end, |until| until.max(end)));
        // A beat that was lost on its way holds back none after it.
        self.waiting.store(false, Ordering::Release);
        self.changed.notify_all();
    }

    fn stop(&self) {
        self.asked().stop = true;
        self.changed.notify_all();
    }

    /// Park until a beat is wanted. Returns false on the stop. Past its end,
    /// one last beat comes, so what moved is set where it rests.
    fn next(&self) -> bool {
        let mut asked = self.asked();
        while asked.until.is_none() && !asked.stop {
            asked = self.changed.wait(asked).unwrap_or_else(PoisonError::into_inner);
        }
        if asked.until.is_some_and(|until| Instant::now() >= until) {
            asked.until = None;
        }
        !asked.stop
    }
}

/// Beat until the stop: `compose` waits for a frame, and `signal` says
/// whether the host will hear of it.
fn beat(shared: &Shared, compose: impl Fn(), signal: impl Fn() -> bool) {
    while shared.next() {
        compose();
        if !shared.waiting.swap(true, Ordering::AcqRel) && !signal() {
            shared.waiting.store(false, Ordering::Release);
        }
    }
}

/// Wait for the desktop's next frame, or about as long.
fn wait_for_frame() {
    let begun = Instant::now();
    if !flush_composition() || begun.elapsed() < SHORTEST_FRAME {
        thread::sleep(FRAME_STAND_IN);
    }
}

/// The desktop's frames as signals to the host. Dropping it stops it.
pub struct FrameBeat {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl FrameBeat {
    /// Start the thread, parked. `poster` hears `FrameComposed` for each
    /// beat.
    pub fn start(poster: WorkerPoster) -> io::Result<FrameBeat> {
        let shared = Arc::new(Shared::default());
        let own = Arc::clone(&shared);
        let thread = thread::Builder::new().name("glass-frames".to_owned()).spawn(move || {
            beat(&own, wait_for_frame, || poster.post_signal(SystemEvent::FrameComposed).is_ok());
        })?;
        Ok(FrameBeat { shared, thread: Some(thread) })
    }

    /// Beat with each composed frame until `end`, and once after it. A later
    /// end already asked for stands.
    pub fn beat_until(&self, end: Instant) {
        self.shared.beat_until(end);
    }

    /// The last beat was handled: the next frame may signal another.
    pub fn heard(&self) {
        self.shared.waiting.store(false, Ordering::Release);
    }

    /// Tell the thread to stop, without waiting.
    pub fn signal_stop(&self) {
        self.shared.stop();
    }

    /// Wait for the thread until `deadline`; one the compositor still holds
    /// then is let go.
    pub fn finish_by(&mut self, deadline: Instant) {
        if self.thread.take().is_some_and(|thread| join_by(thread, deadline).is_err()) {
            eprintln!("hexway: the frame beat still waits on the compositor; its thread ends with the frame");
        }
    }
}

impl Drop for FrameBeat {
    fn drop(&mut self) {
        self.signal_stop();
        self.finish_by(Instant::now() + WATCH_STOP_LIMIT);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FrameBeat, Shared, beat};
    use crate::platform::WorkerPoster;
    use std::cell::Cell;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    /// Beat over `frames` composed frames, then stop; `each` runs in each.
    /// Returns how many beats were signalled.
    fn beats(shared: &Shared, frames: usize, heard: bool, each: impl Fn(usize)) -> usize {
        let (frame, signalled) = (Cell::new(0), Cell::new(0));
        let compose = || {
            frame.set(frame.get() + 1);
            each(frame.get());
            if frame.get() == frames {
                shared.stop();
            }
        };
        beat(shared, compose, || {
            signalled.set(signalled.get() + 1);
            if heard {
                shared.waiting.store(false, Ordering::Release);
            }
            true
        });
        signalled.get()
    }

    #[test]
    fn a_beat_not_heard_yet_holds_back_the_ones_after_it() {
        let shared = Shared::default();
        shared.beat_until(Instant::now() + Duration::from_secs(60));
        assert_eq!(beats(&shared, 5, false, |_| {}), 1);
    }

    #[test]
    fn a_heard_beat_lets_the_next_frame_signal_and_so_does_a_new_motion() {
        let shared = Shared::default();
        shared.beat_until(Instant::now() + Duration::from_secs(60));
        assert_eq!(beats(&shared, 5, true, |_| {}), 5);
        let shared = Shared::default();
        shared.beat_until(Instant::now() + Duration::from_secs(60));
        let asked_again = |frame| {
            if frame == 3 {
                shared.beat_until(Instant::now());
            }
        };
        assert_eq!(beats(&shared, 5, false, asked_again), 2, "a lost signal never ends the beat for good");
    }

    #[test]
    fn past_its_end_one_last_beat_comes_and_the_thread_parks() {
        let shared = Shared::default();
        shared.beat_until(Instant::now());
        assert!(shared.next(), "the last one");
        assert!(shared.asked().until.is_none(), "then it parks");
        let end = Instant::now() + Duration::from_secs(60);
        shared.beat_until(end);
        shared.beat_until(Instant::now());
        assert_eq!(shared.asked().until, Some(end), "a shorter motion never cuts a longer one");
        shared.stop();
        assert!(!shared.next());
    }

    #[test]
    fn a_parked_beat_stops_when_told() {
        let mut frames = FrameBeat::start(WorkerPoster::nowhere()).expect("a thread");
        frames.heard();
        frames.signal_stop();
        let begun = Instant::now();
        frames.finish_by(begun + Duration::from_secs(20));
        assert!(begun.elapsed() < Duration::from_secs(20), "joined, not let go");
    }
}
