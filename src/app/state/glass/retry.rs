//! When lost glass, or a signal Windows would not say, is tried again: a few
//! times, each wait longer, then only once something changed.

// -- Std Imports --
use std::time::{Duration, Instant};

/// The waits before each try. The first already outlasts the handler that
/// met the loss, so what the windows held is off them.
const RETRY_WAITS: [Duration; 3] = [Duration::from_secs(1), Duration::from_secs(5), Duration::from_secs(30)];

/// A failure after this long without one is another failure, which has every
/// try again.
const FRESH_AFTER: Duration = Duration::from_secs(60);

/// What follows for the timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RetryStep {
    /// It stays as it is, running or not.
    Keep,
    Wait(Duration),
    Stop,
}

#[derive(Debug, Default)]
pub(super) struct GlassRetry {
    tries: usize,
    /// Since when nothing is due.
    well: Option<Instant>,
    waiting: bool,
    anew: bool,
}

impl GlassRetry {
    /// What follows at `now` while a try is due, or not.
    pub(super) fn after(&mut self, due: bool, now: Instant) -> RetryStep {
        let anew = std::mem::take(&mut self.anew);
        if !due {
            let step = if self.waiting { RetryStep::Stop } else { RetryStep::Keep };
            self.waiting = false;
            self.well.get_or_insert(now);
            return step;
        }
        let well = self.well.take();
        if anew || well.is_some_and(|since| now.saturating_duration_since(since) >= FRESH_AFTER) {
            self.tries = 0;
        } else if self.waiting {
            return RetryStep::Keep;
        }
        let Some(wait) = RETRY_WAITS.get(self.tries) else {
            return RetryStep::Keep;
        };
        self.tries += 1;
        self.waiting = true;
        RetryStep::Wait(*wait)
    }

    /// Something changed that may have been in the way: every try again.
    pub(super) fn begin_again(&mut self) {
        self.anew = true;
    }

    /// The wait ran out.
    pub(super) fn ticked(&mut self) {
        self.waiting = false;
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GlassRetry, RetryStep};
    use std::time::{Duration, Instant};

    fn wait(seconds: u64) -> RetryStep {
        RetryStep::Wait(Duration::from_secs(seconds))
    }

    #[test]
    fn a_failure_that_lasts_is_tried_three_times_ever_further_apart_and_then_left() {
        let (mut retry, mut now) = (GlassRetry::default(), Instant::now());
        for seconds in [1, 5, 30] {
            assert_eq!(retry.after(true, now), wait(seconds));
            assert_eq!(retry.after(true, now), RetryStep::Keep, "each frame that fails meanwhile waits");
            now += Duration::from_secs(seconds);
            retry.ticked();
        }
        assert_eq!(retry.after(true, now), RetryStep::Keep, "spent");
        retry.begin_again();
        assert_eq!(retry.after(true, now), wait(1), "a change has them all again");
    }

    #[test]
    fn a_change_during_a_long_wait_shortens_it() {
        let (mut retry, now) = (GlassRetry::default(), Instant::now());
        retry.after(true, now);
        retry.ticked();
        assert_eq!(retry.after(true, now), wait(5));
        retry.begin_again();
        assert_eq!(retry.after(true, now), wait(1));
    }

    #[test]
    fn a_failure_long_after_the_last_was_over_has_every_try_and_one_that_lasts_has_not() {
        let (mut retry, now) = (GlassRetry::default(), Instant::now());
        retry.after(true, now);
        retry.ticked();
        assert_eq!(retry.after(false, now), RetryStep::Keep);
        let later = now + Duration::from_secs(3600);
        assert_eq!(retry.after(true, later), wait(1));
        for seconds in [5, 30] {
            retry.ticked();
            assert_eq!(retry.after(true, later), wait(seconds));
        }
        retry.ticked();
        assert_eq!(retry.after(true, later + Duration::from_secs(3600)), RetryStep::Keep);
    }

    #[test]
    fn a_wait_ends_with_what_it_was_for() {
        let (mut retry, now) = (GlassRetry::default(), Instant::now());
        assert_eq!(retry.after(false, now), RetryStep::Keep);
        retry.after(true, now);
        assert_eq!(retry.after(false, now), RetryStep::Stop);
        assert_eq!(retry.after(false, now), RetryStep::Keep);
    }
}
