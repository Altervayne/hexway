//! The recording thread's pacing and its stop. `FrameClock` is a
//! high-resolution waitable timer the thread sleeps on until each tick is
//! due, at zero CPU between ticks; `RecordingStop` is a manual-reset event
//! any thread can raise, waited on beside the timer, so a stop wakes the
//! thread at once rather than at its next tick. The stop's handle crosses
//! threads as integer bits inside an `Arc`, and is closed once the last clone
//! is gone, so it outlives every wait on it.

// -- Std Imports --
use std::marker::PhantomData;
use std::sync::Arc;
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CREATE_EVENT_MANUAL_RESET, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateEventExW, CreateWaitableTimerExW,
    EVENT_ALL_ACCESS, GetCurrentThread, INFINITE, SetEvent, SetThreadPriority, SetWaitableTimer,
    THREAD_PRIORITY_BELOW_NORMAL, TIMER_ALL_ACCESS, WaitForMultipleObjects, WaitForSingleObject,
};
use windows::core::PCWSTR;

// -- Crate Imports --
use super::super::most_recent_error_code;
use super::{RecordingFailure, RecordingStep, failed_at, refused_at};

/// 100-nanosecond units in a nanosecond's count, for a timer's due time.
const NANOSECONDS_PER_UNIT: u128 = 100;

/// What a wait on the clock ended with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockWake {
    /// The moment waited for came.
    Due,
    /// The stop was raised.
    Stopped,
}

// ########
// # Stop #
// ########

/// The owned event handle, as integer bits so it is `Send` and `Sync`.
struct StopHandle {
    bits: isize,
}

impl StopHandle {
    fn handle(&self) -> HANDLE {
        HANDLE(self.bits as *mut core::ffi::c_void)
    }
}

impl Drop for StopHandle {
    fn drop(&mut self) {
        // SAFETY: closes the event this value created, once, after the last
        // clone that could wait on it is gone.
        unsafe {
            let _ = CloseHandle(self.handle());
        }
    }
}

/// A stop any thread can raise; it stays raised.
#[derive(Clone)]
pub struct RecordingStop {
    event: Arc<StopHandle>,
}

impl RecordingStop {
    pub fn new() -> Result<RecordingStop, RecordingFailure> {
        // SAFETY: creates an unnamed manual-reset event, not yet raised,
        // owned by the handle value and closed by its drop.
        let event = unsafe { CreateEventExW(None, PCWSTR::null(), CREATE_EVENT_MANUAL_RESET, EVENT_ALL_ACCESS.0) }
            .map_err(failed_at(RecordingStep::Clock))?;
        Ok(RecordingStop { event: Arc::new(StopHandle { bits: event.0 as isize }) })
    }

    /// Raise the stop, waking a wait on it.
    pub fn raise(&self) {
        // SAFETY: the event is open while this clone holds it.
        if unsafe { SetEvent(self.event.handle()) }.is_err() {
            eprintln!("hexway: the recording's stop could not be raised (error {})", most_recent_error_code());
        }
    }

    /// Whether the stop is raised, without waiting.
    pub fn is_raised(&self) -> bool {
        // SAFETY: a zero-length wait on the open event.
        unsafe { WaitForSingleObject(self.event.handle(), 0) == WAIT_OBJECT_0 }
    }
}

// #########
// # Clock #
// #########

/// The timer the recording thread sleeps on. Not `Send`: it lives and closes
/// on that thread.
pub struct FrameClock {
    timer: HANDLE,
    _not_send: PhantomData<*const ()>,
}

impl FrameClock {
    /// A high-resolution timer, or a plain one where Windows has none.
    pub fn new() -> Result<FrameClock, RecordingFailure> {
        // SAFETY: creates an unnamed auto-reset timer owned by this value and
        // closed by its drop.
        let precise = unsafe {
            CreateWaitableTimerExW(None, PCWSTR::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0)
        };
        // SAFETY: as above, without the high-resolution flag.
        let timer = precise.or_else(|_| unsafe { CreateWaitableTimerExW(None, PCWSTR::null(), 0, TIMER_ALL_ACCESS.0) });
        let timer = timer.map_err(failed_at(RecordingStep::Clock))?;
        Ok(FrameClock { timer, _not_send: PhantomData })
    }

    /// Sleep until `deadline` or until `stop` is raised, whichever is first.
    /// A raised stop wins over a deadline already past.
    pub fn wait_until(&self, deadline: Instant, stop: &RecordingStop) -> Result<ClockWake, RecordingFailure> {
        if stop.is_raised() {
            return Ok(ClockWake::Stopped);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Ok(ClockWake::Due);
        }
        // A negative due time is relative, in 100-nanosecond units.
        let due = -(remaining.as_nanos().div_ceil(NANOSECONDS_PER_UNIT) as i64);
        // SAFETY: an open timer this value owns, set once with no callback.
        unsafe { SetWaitableTimer(self.timer, &due, 0, None, None, false) }.map_err(failed_at(RecordingStep::Clock))?;
        let handles = [stop.event.handle(), self.timer];
        // SAFETY: both handles stay open for the wait: the stop while `stop`
        // is borrowed, the timer while this value lives.
        let woken = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
        match woken.0.wrapping_sub(WAIT_OBJECT_0.0) {
            0 => Ok(ClockWake::Stopped),
            1 => Ok(ClockWake::Due),
            _ => Err(RecordingFailure { code: most_recent_error_code(), ..refused_at(RecordingStep::Clock) }),
        }
    }
}

impl Drop for FrameClock {
    fn drop(&mut self) {
        // SAFETY: closes the timer this value created, once, on its thread.
        unsafe {
            let _ = CloseHandle(self.timer);
        }
    }
}

/// Run the calling thread below normal priority, as the software encoder's
/// recording thread does so it never starves the bars.
pub fn lower_thread_priority() {
    // SAFETY: the current thread's pseudo handle, which needs no closing.
    if unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) }.is_err() {
        eprintln!("hexway: the recording thread keeps its priority (error {})", most_recent_error_code());
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ClockWake, FrameClock, RecordingStop};
    use std::time::{Duration, Instant};

    #[test]
    fn the_clock_wakes_when_due_and_at_once_for_a_moment_already_past() {
        let clock = FrameClock::new().expect("a timer");
        let stop = RecordingStop::new().expect("an event");
        let started = Instant::now();
        assert_eq!(clock.wait_until(started + Duration::from_millis(20), &stop), Ok(ClockWake::Due));
        assert!(started.elapsed() >= Duration::from_millis(19));
        assert_eq!(clock.wait_until(started, &stop), Ok(ClockWake::Due));
    }

    #[test]
    fn a_stop_raised_on_another_thread_ends_a_long_wait_at_once_and_stays_raised() {
        let clock = FrameClock::new().expect("a timer");
        let stop = RecordingStop::new().expect("an event");
        assert!(!stop.is_raised());
        let raiser = stop.clone();
        let thread = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            raiser.raise();
        });
        let started = Instant::now();
        assert_eq!(clock.wait_until(started + Duration::from_secs(30), &stop), Ok(ClockWake::Stopped));
        assert!(started.elapsed() < Duration::from_secs(5));
        thread.join().expect("the raiser ends");
        assert!(stop.is_raised());
        assert_eq!(clock.wait_until(Instant::now(), &stop), Ok(ClockWake::Stopped), "a stop wins over a due tick");
    }
}
