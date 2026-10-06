//! The app-wide timers: their ids and periods, and the routing that turns a tick
//! into work. Every timer lives on the host window, so a tick is matched by the
//! window it fired on and then by its id.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::platform::TimerId;

/// The clock's repeating timer on the host, and its one-second period. One tick
/// repaints every bar, so a bar never owns a timer of its own.
pub(super) const CLOCK_TIMER: TimerId = TimerId(1);
pub(super) const CLOCK_TICK: Duration = Duration::from_secs(1);

// #################
// # Timer routing #
// #################

/// The work a timer tick asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TimerTick {
    /// The clock ticked: every bar repaints with the new time.
    Clock,
    /// No timer of ours: an unknown id, or a tick on a window other than the
    /// host. It is ignored.
    Unrecognized,
}

/// Route a tick by the window it fired on, then by its id. Only the host owns
/// timers, so the same id on any other window is not ours.
pub(super) fn route_timer_tick(fired_on_host: bool, timer: TimerId) -> TimerTick {
    if !fired_on_host {
        return TimerTick::Unrecognized;
    }
    match timer {
        CLOCK_TIMER => TimerTick::Clock,
        _ => TimerTick::Unrecognized,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CLOCK_TIMER, TimerTick, route_timer_tick};
    use crate::platform::TimerId;

    #[test]
    fn the_clock_timer_on_the_host_is_a_clock_tick() {
        assert_eq!(route_timer_tick(true, CLOCK_TIMER), TimerTick::Clock);
    }

    #[test]
    fn the_clock_id_on_another_window_is_ignored() {
        assert_eq!(
            route_timer_tick(false, CLOCK_TIMER),
            TimerTick::Unrecognized
        );
    }

    #[test]
    fn an_unknown_id_on_the_host_is_ignored() {
        let unknown = TimerId(CLOCK_TIMER.0 + 1);
        assert_eq!(route_timer_tick(true, unknown), TimerTick::Unrecognized);
    }
}
