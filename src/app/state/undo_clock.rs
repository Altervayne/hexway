//! The ten seconds a removal waits for its Undo. They hold while the pointer
//! rests on the line that offers it.

// -- Std Imports --
use std::time::{Duration, Instant};

/// How long a removal waits for Undo.
pub(super) const UNDO_TIME: Duration = Duration::from_secs(10);

/// The time a removal has left.
#[derive(Clone, Copy, Debug)]
pub(super) struct UndoClock {
    left: Duration,
    /// When `left` was last counted down.
    since: Instant,
}

impl UndoClock {
    pub(super) fn new(now: Instant) -> UndoClock {
        UndoClock { left: UNDO_TIME, since: now }
    }

    /// Count down to `now`, unless the pointer is `resting` on its line.
    /// Whether its time is up.
    pub(super) fn count(&mut self, now: Instant, resting: bool) -> bool {
        if !resting {
            self.left = self.left.saturating_sub(now.saturating_duration_since(self.since));
        }
        self.since = now;
        self.left.is_zero()
    }

    /// The share of its time left, from 1 down to 0.
    pub(super) fn share(&self) -> f32 {
        self.left.as_secs_f32() / UNDO_TIME.as_secs_f32()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{UNDO_TIME, UndoClock};
    use std::time::{Duration, Instant};

    #[test]
    fn the_clock_counts_ten_seconds_and_holds_while_the_pointer_rests_on_its_line() {
        let start = Instant::now();
        let mut clock = UndoClock::new(start);
        assert!(!clock.count(start + Duration::from_secs(4), false));
        assert!(!clock.count(start + Duration::from_secs(30), true), "rested on: the count holds");
        assert!((clock.share() - 0.6).abs() < 0.01, "six of ten seconds left: {}", clock.share());
        assert!(!clock.count(start + Duration::from_secs(35), false), "five more counted");
        assert!(clock.count(start + Duration::from_secs(36), false), "the last one: its time is up");
        assert_eq!((clock.share(), UNDO_TIME), (0.0, Duration::from_secs(10)));
    }
}
