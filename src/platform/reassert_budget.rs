//! The cap on a bar's posted appbar re-asserts. Two appbars whose negotiations
//! disagree, for one when the shell trims `ABM_SETPOS` differently from the
//! query, can answer each other's moves without end. A bar re-asserts at most
//! `REASSERTS_PER_WINDOW` times in any `BUDGET_WINDOW`; further layout
//! notifications are ignored until the oldest of those falls out of the window.

// -- Std Imports --
use std::time::{Duration, Instant};

const REASSERTS_PER_WINDOW: usize = 3;
const BUDGET_WINDOW: Duration = Duration::from_secs(1);

// ###################
// # Reassert budget #
// ###################

/// When a bar's most recent re-asserts were posted, oldest first.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ReassertBudget {
    recent: [Option<Instant>; REASSERTS_PER_WINDOW],
}

impl ReassertBudget {
    /// Spend one re-assert at `now`, or refuse when the bar already posted its
    /// share within the window. A refusal spends nothing.
    pub(super) fn try_spend(&mut self, now: Instant) -> bool {
        if let Some(oldest) = self.recent[0] {
            if now.saturating_duration_since(oldest) < BUDGET_WINDOW {
                return false;
            }
        }
        self.recent.rotate_left(1);
        self.recent[REASSERTS_PER_WINDOW - 1] = Some(now);
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BUDGET_WINDOW, REASSERTS_PER_WINDOW, ReassertBudget};
    use std::time::{Duration, Instant};

    #[test]
    fn a_burst_is_cut_off_after_its_share() {
        let start = Instant::now();
        let mut budget = ReassertBudget::default();
        for step in 0..REASSERTS_PER_WINDOW as u64 {
            assert!(budget.try_spend(start + Duration::from_millis(step * 10)));
        }
        assert!(!budget.try_spend(start + Duration::from_millis(500)));
    }

    #[test]
    fn the_bar_reasserts_again_once_the_window_passes() {
        let start = Instant::now();
        let mut budget = ReassertBudget::default();
        for _ in 0..REASSERTS_PER_WINDOW {
            assert!(budget.try_spend(start));
        }
        assert!(!budget.try_spend(start + BUDGET_WINDOW - Duration::from_millis(1)));
        assert!(budget.try_spend(start + BUDGET_WINDOW));
    }

    #[test]
    fn spaced_reasserts_are_never_refused() {
        let start = Instant::now();
        let mut budget = ReassertBudget::default();
        for step in 0..10 {
            assert!(budget.try_spend(start + Duration::from_millis(step * 400)));
        }
    }

    #[test]
    fn a_refusal_does_not_push_the_window_back() {
        let start = Instant::now();
        let mut budget = ReassertBudget::default();
        for _ in 0..REASSERTS_PER_WINDOW {
            budget.try_spend(start);
        }
        for step in 1..10 {
            assert!(!budget.try_spend(start + Duration::from_millis(step * 90)));
        }
        assert!(budget.try_spend(start + BUDGET_WINDOW));
    }
}
