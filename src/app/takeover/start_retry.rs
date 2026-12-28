//! The take a start makes, tried again. At the first sign-in after a
//! restart Explorer can still be starting its taskbar when Hexway's start
//! takes its place, and a take refused for what such an Explorer causes
//! goes again after each wait of `START_RETRY_WAITS`, then stops. A start
//! that finds another process settling the record waits the same way for the
//! lock, before its settle or its take. The tries
//! stop once the person acts on the takeover, the hold is taken another
//! way, or the settings no longer allow the take. Only the last refusal is
//! said; when Explorer had started within `EXPLORER_STARTING` of the first
//! try, it says Explorer's taskbar was not ready yet. Pure.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::touch_check::ShellTouch;
use super::way_back::TakeRefusal;

/// The waits before each try after the first.
pub(in crate::app) const START_RETRY_WAITS: [Duration; 3] =
    [Duration::from_secs(2), Duration::from_secs(4), Duration::from_secs(8)];
/// An Explorer that started this recently may still be starting its
/// taskbar.
pub(in crate::app) const EXPLORER_STARTING: Duration = Duration::from_secs(30);

/// Whether an Explorer that started `age` ago may still be starting its
/// taskbar; an age unread is not.
pub(in crate::app) fn explorer_starting(age: Option<Duration>) -> bool {
    age.is_some_and(|age| age < EXPLORER_STARTING)
}

/// Whether a take refused as `refusal` is one an Explorer still starting
/// causes: auto-hide not read in time or that does not land, a hide that does
/// not, a tray role not taken, or a probe icon that Explorer's tray did not
/// read or forward. So is Hexway's tray not first: Explorer raises its own
/// again on its own, and can still be ahead when one try's wait ends.
pub(in crate::app) fn retried(refusal: TakeRefusal) -> bool {
    match refusal {
        TakeRefusal::StateUnread | TakeRefusal::StateNotApplied | TakeRefusal::NotHidden | TakeRefusal::NoTray => true,
        TakeRefusal::WindowsChanged(touch) => {
            matches!(touch, ShellTouch::FirstTray | ShellTouch::IconLayouts | ShellTouch::Forwarding)
        }
        TakeRefusal::NoGuardian | TakeRefusal::NoRecord => false,
    }
}

/// What follows a refused try.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum RetryStep {
    /// Try again after this wait.
    Again(Duration),
    /// That was the last try: say the refusal.
    Last,
}

/// The tries of one start's take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct StartRetry {
    /// The tries made so far.
    tries: usize,
    /// A try is due once the wait ends.
    pending: bool,
    /// The take's trial, as the start asked for it.
    trial: Option<bool>,
    /// Explorer had started within `EXPLORER_STARTING` of the first try.
    explorer_starting: bool,
    /// The start has not settled the record yet: its tries are for the lock.
    settling: bool,
}

impl StartRetry {
    /// A start is about to settle the record, `again` when it already waited
    /// for the lock.
    pub(in crate::app) fn begin_settle(&mut self, again: bool) {
        if !again {
            *self = StartRetry { settling: true, ..StartRetry::default() };
        }
        self.try_made();
    }

    /// Whether the start still waits for the lock to settle the record.
    pub(in crate::app) fn waits_to_settle(&self) -> bool {
        self.settling
    }

    /// A start's take begins, on a trial as `trial` says, Explorer having
    /// started `explorer_age` before.
    pub(in crate::app) fn begin(trial: Option<bool>, explorer_age: Option<Duration>) -> StartRetry {
        StartRetry { tries: 0, pending: false, trial, explorer_starting: explorer_starting(explorer_age), settling: false }
    }

    /// A try begins. Returns its number, counting from 1.
    pub(in crate::app) fn try_made(&mut self) -> usize {
        self.pending = false;
        self.tries += 1;
        self.tries
    }

    /// The try was refused as `refusal`, `None` when it was refused before
    /// the take began.
    pub(in crate::app) fn refused(&mut self, refusal: Option<TakeRefusal>) -> RetryStep {
        self.after_try(refusal.is_some_and(retried))
    }

    /// The try found another process settling the record or taking the
    /// taskbar, which it is done with soon.
    pub(in crate::app) fn lock_held(&mut self) -> RetryStep {
        self.after_try(true)
    }

    fn after_try(&mut self, again: bool) -> RetryStep {
        let wait = START_RETRY_WAITS.get(self.tries.saturating_sub(1)).copied();
        match wait.filter(|_| again) {
            Some(wait) => {
                self.pending = true;
                RetryStep::Again(wait)
            }
            None => {
                self.pending = false;
                RetryStep::Last
            }
        }
    }

    /// No try is due any more.
    pub(in crate::app) fn stop(&mut self) {
        self.pending = false;
    }

    /// The wait ended, Hexway holding the taskbar when `holds`, the
    /// settings allowing the take when `allowed`. Returns whether the try
    /// goes; one that does not stops the tries.
    pub(in crate::app) fn due(&mut self, holds: bool, allowed: bool) -> bool {
        let goes = self.pending && !holds && allowed;
        self.pending = false;
        goes
    }

    /// The take's trial, as the start asked for it.
    pub(in crate::app) fn trial(&self) -> Option<bool> {
        self.trial
    }

    /// Whether Explorer had started within `EXPLORER_STARTING` of the first
    /// try.
    pub(in crate::app) fn explorer_was_starting(&self) -> bool {
        self.explorer_starting
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EXPLORER_STARTING, RetryStep, START_RETRY_WAITS, StartRetry, explorer_starting, retried};
    use crate::app::takeover::touch_check::ShellTouch;
    use crate::app::takeover::way_back::TakeRefusal;
    use std::time::Duration;

    #[test]
    fn a_refusal_a_starting_explorer_causes_is_tried_again_and_any_other_is_not() {
        for refusal in [TakeRefusal::StateUnread, TakeRefusal::StateNotApplied, TakeRefusal::NotHidden, TakeRefusal::NoTray] {
            assert!(retried(refusal), "{refusal:?}");
        }
        assert!(retried(TakeRefusal::WindowsChanged(ShellTouch::IconLayouts)));
        assert!(retried(TakeRefusal::WindowsChanged(ShellTouch::Forwarding)));
        assert!(retried(TakeRefusal::WindowsChanged(ShellTouch::FirstTray)), "Explorer's tray was raised over it");
        for refusal in [TakeRefusal::NoGuardian, TakeRefusal::NoRecord, TakeRefusal::WindowsChanged(ShellTouch::AppbarCopy)] {
            assert!(!retried(refusal), "{refusal:?}");
        }
    }

    #[test]
    fn a_take_refused_every_time_goes_again_after_each_wait_and_then_stops() {
        let mut retry = StartRetry::begin(Some(true), None);
        let mut waits = Vec::new();
        let mut tried;
        loop {
            tried = retry.try_made();
            match retry.refused(Some(TakeRefusal::NotHidden)) {
                RetryStep::Again(wait) => {
                    waits.push(wait);
                    assert!(retry.due(false, true), "try {tried} is followed by another");
                }
                RetryStep::Last => break,
            }
        }
        assert_eq!(waits, START_RETRY_WAITS);
        assert_eq!(tried, START_RETRY_WAITS.len() + 1, "the first try and one after each wait");
        assert_eq!(waits, [Duration::from_secs(2), Duration::from_secs(4), Duration::from_secs(8)]);
        assert!(!retry.due(false, true), "nothing is due after the last");
        assert_eq!(retry.trial(), Some(true), "every try keeps the start's trial");
    }

    #[test]
    fn a_start_that_finds_the_lock_held_settles_once_it_is_free_or_stops_after_the_last_wait() {
        let mut freed = StartRetry::default();
        freed.begin_settle(false);
        assert_eq!(freed.lock_held(), RetryStep::Again(START_RETRY_WAITS[0]));
        assert!(freed.waits_to_settle() && freed.due(false, true));
        freed.begin_settle(true);
        let taking = StartRetry::begin(None, None);
        assert!(!taking.waits_to_settle(), "settled: the take has its own tries");
        let mut never = StartRetry::default();
        never.begin_settle(false);
        let mut waits = Vec::new();
        while let RetryStep::Again(wait) = never.lock_held() {
            waits.push(wait);
            assert!(never.due(false, true));
            never.begin_settle(true);
        }
        assert_eq!(waits, START_RETRY_WAITS);
        assert!(!never.due(false, true), "nothing is due after the last");
        let mut stopped = StartRetry::default();
        stopped.begin_settle(false);
        stopped.lock_held();
        stopped.stop();
        assert!(!stopped.due(false, true), "the person acted");
    }

    #[test]
    fn a_take_that_finds_the_lock_held_goes_again_too() {
        let mut retry = StartRetry::begin(None, None);
        retry.try_made();
        assert_eq!(retry.lock_held(), RetryStep::Again(START_RETRY_WAITS[0]));
    }

    #[test]
    fn a_refusal_not_tried_again_is_the_last_at_once() {
        let mut retry = StartRetry::begin(None, None);
        retry.try_made();
        assert_eq!(retry.refused(Some(TakeRefusal::NoRecord)), RetryStep::Last);
        retry.try_made();
        assert_eq!(retry.refused(None), RetryStep::Last, "refused before the take began");
        assert!(!retry.due(false, true));
    }

    #[test]
    fn the_tries_stop_when_the_person_acts_the_hold_is_taken_or_the_settings_forbid_it() {
        let pending = || {
            let mut retry = StartRetry::begin(None, None);
            retry.try_made();
            assert_eq!(retry.refused(Some(TakeRefusal::NoTray)), RetryStep::Again(START_RETRY_WAITS[0]));
            retry
        };
        let mut acted = pending();
        acted.stop();
        assert!(!acted.due(false, true), "the person acted");
        let mut held = pending();
        assert!(!held.due(true, true), "held another way");
        assert!(!held.due(false, true), "and stopped for good");
        let mut forbidden = pending();
        assert!(!forbidden.due(false, false), "the settings forbid it");
        assert!(pending().due(false, true), "else the try goes");
    }

    #[test]
    fn an_explorer_that_started_within_the_bound_of_the_first_try_was_still_starting() {
        assert!(explorer_starting(Some(Duration::ZERO)));
        assert!(explorer_starting(Some(EXPLORER_STARTING - Duration::from_millis(1))));
        assert!(!explorer_starting(Some(EXPLORER_STARTING)));
        assert!(!explorer_starting(None), "an age unread");
        assert!(StartRetry::begin(None, Some(Duration::from_secs(4))).explorer_was_starting());
        assert!(!StartRetry::begin(None, Some(Duration::from_secs(90))).explorer_was_starting());
    }
}
