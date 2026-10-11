//! The time a read may take, checked every 1,024 steps rather than on each
//! one, against an injected stopwatch so a slowed clock can test it. A read
//! that runs out of time stops where it is and says so; it never hangs the
//! thread that runs it.

// -- Std Imports --
use std::time::{Duration, Instant};

/// Worker time one file's read may take, reading and expanding together.
pub const READ_TIME: Duration = Duration::from_secs(2);

/// Steps between two looks at the stopwatch.
const CHECK_EVERY: u32 = 1024;

/// Time since a read began.
pub trait Stopwatch {
    fn elapsed(&self) -> Duration;
}

impl Stopwatch for Instant {
    fn elapsed(&self) -> Duration {
        Instant::elapsed(self)
    }
}

/// What is left of a read's time.
pub struct Budget<'a> {
    stopwatch: &'a dyn Stopwatch,
    limit: Duration,
    steps: u32,
    spent: bool,
}

impl<'a> Budget<'a> {
    pub fn new(stopwatch: &'a dyn Stopwatch, limit: Duration) -> Budget<'a> {
        Budget {
            stopwatch,
            limit,
            steps: 0,
            spent: false,
        }
    }

    /// Count one step; false once the time is spent, and from then on.
    pub fn step(&mut self) -> bool {
        if self.spent {
            return false;
        }
        self.steps = self.steps.wrapping_add(1);
        if self.steps % CHECK_EVERY == 0 && self.stopwatch.elapsed() > self.limit {
            self.spent = true;
        }
        !self.spent
    }

    pub fn is_spent(&self) -> bool {
        self.spent
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Budget;
    use crate::calendar::test_support::{SlowClock, StoppedClock};
    use std::cell::Cell;
    use std::time::Duration;

    #[test]
    fn a_budget_runs_out_once_the_clock_passes_its_limit_and_stays_out() {
        let clock = SlowClock {
            now: Cell::new(Duration::ZERO),
            tick: Duration::from_millis(500),
        };
        let mut budget = Budget::new(&clock, Duration::from_secs(2));
        let steps = (0..100_000).take_while(|_| budget.step()).count();
        assert_eq!(steps, 1024 * 5 - 1);
        assert!(budget.is_spent() && !budget.step());
        let mut endless = Budget::new(&StoppedClock, Duration::from_secs(2));
        assert!((0..10_000).all(|_| endless.step()));
    }
}
