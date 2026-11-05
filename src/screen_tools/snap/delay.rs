//! A still's delay: the choices the Delay menu offers, and the countdown a
//! chosen delay runs between the overlay closing and a fresh grab. The
//! countdown shows whole seconds left, rounded up, and wakes at each second's
//! end and at its own, so the chip says each number once and the grab comes
//! on time.

// -- Std Imports --
use std::time::{Duration, Instant};

/// The delays the menu offers, in seconds, in its order; 0 is none.
pub const DELAYS: [u8; 4] = [0, 3, 5, 10];

/// A countdown under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Countdown {
    ends: Instant,
}

impl Countdown {
    /// A countdown of `seconds` from `now`.
    pub fn new(seconds: u8, now: Instant) -> Countdown {
        Countdown { ends: now + Duration::from_secs(u64::from(seconds)) }
    }

    /// The whole seconds left at `now`, rounded up; 0 once it has run.
    pub fn seconds_left(&self, now: Instant) -> u32 {
        let left = self.ends.saturating_duration_since(now);
        let whole = left.as_secs() as u32;
        if left.subsec_nanos() > 0 { whole + 1 } else { whole }
    }

    /// Whether it has run at `now`.
    pub fn done(&self, now: Instant) -> bool {
        now >= self.ends
    }

    /// How long from `now` until the number shown changes, or the countdown
    /// ends.
    pub fn next_wake(&self, now: Instant) -> Duration {
        let left = self.ends.saturating_duration_since(now);
        let into_second = Duration::from_nanos(u64::from(left.subsec_nanos()));
        if into_second.is_zero() { left.min(Duration::from_secs(1)) } else { into_second }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Countdown, DELAYS};
    use std::time::{Duration, Instant};

    #[test]
    fn the_menu_offers_none_and_three_five_and_ten_seconds() {
        assert_eq!(DELAYS, [0, 3, 5, 10]);
    }

    #[test]
    fn the_seconds_shown_round_up_and_reach_zero_at_the_end() {
        let start = Instant::now();
        let countdown = Countdown::new(3, start);
        let at = |millis: u64| start + Duration::from_millis(millis);
        assert_eq!(countdown.seconds_left(start), 3);
        assert_eq!(countdown.seconds_left(at(1)), 3, "3 until a whole second has gone");
        assert_eq!(countdown.seconds_left(at(1000)), 2);
        assert_eq!(countdown.seconds_left(at(2999)), 1);
        assert_eq!(countdown.seconds_left(at(3000)), 0);
        assert!(!countdown.done(at(2999)) && countdown.done(at(3000)) && countdown.done(at(9000)));
        assert_eq!(countdown.seconds_left(at(9000)), 0, "never below zero");
    }

    #[test]
    fn it_wakes_when_the_number_changes_and_at_its_end() {
        let start = Instant::now();
        let countdown = Countdown::new(5, start);
        let at = |millis: u64| start + Duration::from_millis(millis);
        assert_eq!(countdown.next_wake(start), Duration::from_secs(1), "the first number holds a second");
        assert_eq!(countdown.next_wake(at(1250)), Duration::from_millis(750));
        assert_eq!(countdown.next_wake(at(4000)), Duration::from_secs(1));
        assert_eq!(countdown.next_wake(at(6000)), Duration::ZERO, "over: wake now");
        assert_eq!(Countdown::new(0, start).next_wake(start), Duration::ZERO, "no delay is no wait");
    }
}
