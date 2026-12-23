//! Paying an owed reconcile when nothing else is about to. A bar can fail to
//! build while its old one is already gone (Explorer restarting refuses the
//! appbar, a surface fails on a healthy device), so every reconcile that
//! still owes one waits and runs again, after 2, 4 and 8 s, then stops: the
//! next change of the settings or the displays, or Explorer coming back,
//! tries once more. A lost device and displays still settling pay it
//! themselves, and take none of the tries.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::AppState;
use super::timers::surface_timers::BAR_RETRY_TIMER;

/// The waits before each try.
const RETRY_WAITS: [Duration; 3] = [Duration::from_secs(2), Duration::from_secs(4), Duration::from_secs(8)];

/// What follows a reconcile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OwedStep {
    /// Every bar is right.
    Paid,
    /// A recovery or a settle under way runs the next one.
    Held,
    /// Try again after this wait.
    Again(Duration),
    /// Every try is spent.
    Spent,
}

/// The tries made since the last reconcile that owed nothing.
#[derive(Debug, Default)]
pub(super) struct BarRetry {
    tries: usize,
}

impl BarRetry {
    /// What follows a reconcile that still owes one or not, `held` while
    /// something else is about to pay it.
    fn after_reconcile(&mut self, owed: bool, held: bool) -> OwedStep {
        if !owed {
            self.tries = 0;
            return OwedStep::Paid;
        }
        if held {
            return OwedStep::Held;
        }
        let Some(wait) = RETRY_WAITS.get(self.tries) else {
            return OwedStep::Spent;
        };
        self.tries += 1;
        OwedStep::Again(*wait)
    }

    /// Explorer is back, so what it refused may work now: every try again.
    pub(super) fn begin_again(&mut self) {
        self.tries = 0;
    }
}

impl AppState {
    /// A reconcile ended: schedule the next try when it owes one.
    pub(super) fn follow_owed_reconcile(&mut self) {
        let held = self.render_device_lost || self.topology_settling;
        match self.bar_retry.after_reconcile(self.reconcile_owed, held) {
            OwedStep::Paid | OwedStep::Held => self.host.handle().stop_timer(BAR_RETRY_TIMER),
            OwedStep::Again(wait) => {
                if let Err(error) = self.host.handle().start_interval_timer(BAR_RETRY_TIMER, wait) {
                    eprintln!("hexway: the next try at the bars could not be scheduled: {error}");
                }
            }
            OwedStep::Spent => {
                self.host.handle().stop_timer(BAR_RETRY_TIMER);
                eprintln!("hexway: a bar is still not right; the next settings, display or Explorer change tries again");
            }
        }
    }

    /// The retry's tick: stop the one-shot timer and reconcile again.
    pub(super) fn on_bar_retry_timer(&mut self) {
        self.host.handle().stop_timer(BAR_RETRY_TIMER);
        self.pay_owed_reconcile();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarRetry, OwedStep, RETRY_WAITS};

    #[test]
    fn a_bar_that_never_builds_is_tried_three_times_and_no_more() {
        let mut retry = BarRetry::default();
        let steps: Vec<OwedStep> = (0..20).map(|_| retry.after_reconcile(true, false)).collect();
        assert_eq!(steps[..3], RETRY_WAITS.map(OwedStep::Again));
        assert!(steps[3..].iter().all(|step| *step == OwedStep::Spent), "{steps:?}");
    }

    #[test]
    fn a_reconcile_that_owes_nothing_and_an_explorer_that_is_back_give_every_try_again() {
        let mut retry = BarRetry { tries: 3 };
        assert_eq!(retry.after_reconcile(false, false), OwedStep::Paid);
        assert_eq!(retry.after_reconcile(true, false), OwedStep::Again(RETRY_WAITS[0]));
        retry.tries = 3;
        retry.begin_again();
        assert_eq!(retry.after_reconcile(true, false), OwedStep::Again(RETRY_WAITS[0]));
    }

    #[test]
    fn a_lost_device_or_settling_displays_take_no_try() {
        let mut retry = BarRetry::default();
        for _ in 0..5 {
            assert_eq!(retry.after_reconcile(true, true), OwedStep::Held);
        }
        assert_eq!(retry.after_reconcile(true, false), OwedStep::Again(RETRY_WAITS[0]));
    }

    /// The body of the function that starts at `head` in `source`.
    fn body<'a>(source: &'a str, head: &str) -> &'a str {
        let from = source.find(head).expect("the function");
        let end = source[from..].find("\n    }\n").expect("its end");
        &source[from..from + end]
    }

    #[test]
    fn every_failed_build_owes_a_reconcile_and_every_reconcile_follows_what_it_owes() {
        let add = body(include_str!("bar_build.rs"), "fn add_bar(");
        let failed = add.split("Err(error) =>").nth(1).expect("one arm for every failure");
        assert!(failed.contains("self.reconcile_owed = true;"));
        assert!(!add.contains("Err(error) if"), "no failure is only logged");
        let reconcile = body(include_str!("reconcile.rs"), "pub(super) fn reconcile(");
        assert!(reconcile.trim_end().ends_with("self.follow_owed_reconcile();"), "{reconcile}");
        assert!(!reconcile.contains("return"), "no way round it");
    }
}
