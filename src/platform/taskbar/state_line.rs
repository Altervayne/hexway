//! The one thread that asks Explorer about the taskbar's auto-hide. Each
//! call can wait on a busy Explorer with no limit, so it waits there, in the
//! order `state_calls.rs` keeps, while its caller waits a bounded time and
//! answers what is sent to its own thread: Explorer lays out its appbars and
//! waits on Hexway's bars meanwhile. The thread starts with the first call
//! and lasts as long as the process, whose end stops it wherever it waits;
//! it is never joined, since Explorer may hold it.

// -- Std Imports --
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{CreateEventW, SetEvent};

// -- Crate Imports --
use super::state_calls::{CallEnd, StateCall, StateCalls, Ticket};
use crate::platform::callback_guard::caught;
use crate::platform::sent_rest::rest_answering_sent_or;
use crate::platform::tray::trace_start;

/// The thread's name; never one of the tray's own, which must not ask.
const LINE_THREAD: &str = "taskbar-state";

/// The calls and the thread that makes them with `make`.
pub(super) struct StateLine {
    make: fn(StateCall) -> Option<u32>,
    desk: Mutex<Desk>,
    asked: Condvar,
}

/// What the callers and the thread share.
struct Desk {
    calls: StateCalls,
    waiting: Vec<(Ticket, Arc<CallEvent>)>,
    /// The thread runs.
    running: bool,
}

impl Desk {
    /// Wake every caller, to look whether its own call ended.
    fn wake_waiting(&self) {
        self.waiting.iter().for_each(|(_, event)| event.signal());
    }
}

impl StateLine {
    /// The line whose thread makes each call with `make`.
    pub(super) const fn new(make: fn(StateCall) -> Option<u32>) -> StateLine {
        let desk = Desk { calls: StateCalls::new(), waiting: Vec::new(), running: false };
        StateLine { make, desk: Mutex::new(desk), asked: Condvar::new() }
    }

    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Have the thread make `call`, and wait at most `bound` for its end,
    /// answering what is sent to this thread meanwhile. `None` when it did
    /// not end in time, or is a read refused behind a late call; a set then
    /// still goes once Explorer answers.
    pub(super) fn ask(&'static self, call: StateCall, bound: Duration) -> Option<CallEnd> {
        // A panic on the line's own thread gives the taskbar back from there:
        // it would wait on itself.
        if thread::current().name() == Some(LINE_THREAD) {
            return None;
        }
        self.ask_waking(call, bound, CallEvent::create())
    }

    /// Ask as `ask` does, woken through `event`. With none, the call is
    /// asked for and not waited for, so a set is never lost.
    fn ask_waking(&'static self, call: StateCall, bound: Duration, event: Option<CallEvent>) -> Option<CallEnd> {
        let event = event.map(Arc::new);
        let ticket = {
            let mut desk = self.desk();
            let ticket = desk.calls.ask(call)?;
            desk.wake_waiting();
            match &event {
                Some(event) => desk.waiting.push((ticket, Arc::clone(event))),
                None => desk.calls.give_up(ticket),
            }
            self.start(&mut desk);
            self.asked.notify_one();
            ticket
        };
        let event = event?;
        let began = Instant::now();
        loop {
            let left = bound.saturating_sub(began.elapsed());
            if let Some(end) = self.look(ticket, left.is_zero()) {
                return end;
            }
            event.rest(left);
        }
    }

    /// Whether the wait for `ticket` is over, with how its call ended, or
    /// `None` once `out_of_time`.
    fn look(&self, ticket: Ticket, out_of_time: bool) -> Option<Option<CallEnd>> {
        let mut desk = self.desk();
        let end = desk.calls.take_end(ticket);
        if end.is_none() && !out_of_time {
            return None;
        }
        desk.waiting.retain(|(waiting, _)| *waiting != ticket);
        if end.is_none() {
            desk.calls.give_up(ticket);
            drop(desk);
            say_late();
        }
        Some(end)
    }

    /// Start the thread when it does not run; one that cannot start is tried
    /// again at the next call.
    fn start(&'static self, desk: &mut Desk) {
        if desk.running {
            return;
        }
        match thread::Builder::new().name(LINE_THREAD.to_owned()).spawn(move || self.run()) {
            Ok(_) => desk.running = true,
            Err(error) => eprintln!("hexway: Windows' taskbar cannot be asked about its auto-hide: {error}"),
        }
    }

    /// Make each call in turn, for as long as the process lasts.
    fn run(&self) {
        let mut desk = self.desk();
        loop {
            let Some(call) = desk.calls.begin() else {
                desk = self.asked.wait(desk).unwrap_or_else(PoisonError::into_inner);
                continue;
            };
            drop(desk);
            let make = self.make;
            let answer = caught(|| make(call)).flatten();
            desk = self.desk();
            desk.calls.end(answer);
            desk.wake_waiting();
        }
    }
}

/// Say that Explorer did not answer in time. A panicking thread may hold the
/// trace's lock, so it leaves no trace line.
fn say_late() {
    eprintln!("hexway: Explorer has not answered about its taskbar's auto-hide in time");
    if !thread::panicking() {
        trace_start("auto-hide call late", String::new);
    }
}

/// An auto-reset event a caller rests on.
pub(in crate::platform) struct CallEvent(HANDLE);

// SAFETY: an event handle may be signalled from any thread; it is closed
// once, with its last owner.
unsafe impl Send for CallEvent {}
// SAFETY: as above; signalling takes no exclusive access.
unsafe impl Sync for CallEvent {}

impl CallEvent {
    pub(in crate::platform) fn create() -> Option<CallEvent> {
        // SAFETY: creates an unnamed event this value owns and closes.
        unsafe { CreateEventW(None, false, false, None) }.ok().map(CallEvent)
    }

    pub(in crate::platform) fn signal(&self) {
        // SAFETY: the event this value keeps open.
        unsafe {
            let _ = SetEvent(self.0);
        }
    }

    /// Rest until the event is signalled or `limit` passes, answering what is
    /// sent to this thread meanwhile.
    pub(in crate::platform) fn rest(&self, limit: Duration) {
        rest_answering_sent_or(self.0, limit);
    }
}

impl Drop for CallEvent {
    fn drop(&mut self) {
        // SAFETY: closes the event this value created, once.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LINE_THREAD, StateLine};
    use crate::platform::taskbar::state_calls::{CallEnd, StateCall};
    use crate::platform::tray::TRAY_THREAD_NAMES;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::time::{Duration, Instant};

    const SHORT: Duration = Duration::from_millis(60);
    const LONG: Duration = Duration::from_secs(20);

    #[test]
    fn the_line_s_thread_is_not_the_tray_s() {
        assert!(!TRAY_THREAD_NAMES.contains(&LINE_THREAD));
    }

    #[test]
    fn a_read_after_a_set_finds_it() {
        static STATE: AtomicU32 = AtomicU32::new(2);
        static LINE: StateLine = StateLine::new(|call| match call {
            StateCall::Read => Some(STATE.load(Ordering::SeqCst)),
            StateCall::Set(bits) => {
                STATE.store(bits, Ordering::SeqCst);
                None
            }
        });
        assert_eq!(LINE.ask(StateCall::Read, LONG), Some(CallEnd::Made(Some(2))));
        assert_eq!(LINE.ask(StateCall::Set(3), LONG), Some(CallEnd::Made(None)));
        assert_eq!(LINE.ask(StateCall::Read, LONG), Some(CallEnd::Made(Some(3))));
    }

    #[test]
    fn a_stuck_call_bounds_its_caller_refuses_reads_at_once_and_lets_the_newest_set_land_last() {
        static STUCK: AtomicBool = AtomicBool::new(true);
        static BEGUN: AtomicBool = AtomicBool::new(false);
        static MADE: Mutex<Vec<StateCall>> = Mutex::new(Vec::new());
        static LINE: StateLine = StateLine::new(|call| {
            BEGUN.store(true, Ordering::SeqCst);
            while STUCK.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(2));
            }
            MADE.lock().expect("no panic holds it").push(call);
            Some(0)
        });
        // Under way before anyone gives up on it: only then is it late. It
        // ends only once every caller below has returned.
        assert_eq!(LINE.ask_waking(StateCall::Set(3), SHORT, None), None);
        while !BEGUN.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(LINE.ask(StateCall::Read, SHORT), None, "Explorer holds the first, and its caller is back");
        // Refused at once: a read that waited here would have no bound to
        // come back at.
        let (back, came_back) = std::sync::mpsc::channel();
        std::thread::spawn(move || back.send(LINE.ask(StateCall::Read, Duration::MAX)));
        assert_eq!(came_back.recv_timeout(LONG), Ok(None), "refused, not queued behind the stuck call");
        assert_eq!(LINE.ask(StateCall::Set(1), SHORT), None);
        assert_eq!(LINE.ask(StateCall::Set(2), SHORT), None);
        STUCK.store(false, Ordering::SeqCst);
        while MADE.lock().expect("no panic holds it").len() < 2 {
            std::thread::sleep(Duration::from_millis(2));
        }
        while LINE.ask(StateCall::Read, LONG).is_none() {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(*MADE.lock().expect("no panic holds it"), [StateCall::Set(3), StateCall::Set(2), StateCall::Read]);
    }

    #[test]
    fn a_set_with_no_event_to_wait_on_still_goes() {
        static STATE: AtomicU32 = AtomicU32::new(3);
        static LINE: StateLine = StateLine::new(|call| {
            if let StateCall::Set(bits) = call {
                STATE.store(bits, Ordering::SeqCst);
            }
            None
        });
        assert_eq!(LINE.ask_waking(StateCall::Set(2), LONG, None), None, "nobody waits for it");
        let began = Instant::now();
        while STATE.load(Ordering::SeqCst) != 2 {
            assert!(began.elapsed() < LONG, "the set was lost");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn a_call_that_panics_reads_as_unknown_and_the_next_one_goes() {
        static FIRST: AtomicBool = AtomicBool::new(true);
        static LINE: StateLine = StateLine::new(|_| {
            assert!(!FIRST.swap(false, Ordering::SeqCst), "the first call fails");
            Some(1)
        });
        assert_eq!(LINE.ask(StateCall::Read, LONG), Some(CallEnd::Made(None)));
        assert_eq!(LINE.ask(StateCall::Read, LONG), Some(CallEnd::Made(Some(1))));
    }
}
