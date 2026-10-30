//! Looking again at a window run as administrator that a click, a routine or a
//! menu asked to come back from minimized or to minimize, apart from any
//! window. Windows may refuse that call, or take it and still drop it unseen,
//! and the fallbacks (switching to the window for a restore, a posted
//! show-minimized for a minimize) answer nothing, so none of them is judged at
//! the call: each window has its own look, `RESTORE_CHECK_DELAY` after it was
//! asked, and a newer act on a window replaces an older one. Each act has its
//! own step table. A restore still minimized and not yet switched to is
//! switched to and looked at once more; still minimized after that, it is said
//! blocked. A minimize finds the window minimized, gone, hidden or cloaked
//! done; still up and its fallback not yet tried, the fallback is tried and the
//! window looked at once more; still up after that, it is said plainly; still
//! up and not responding, it is said so. A look never marks a window as
//! refusing Hexway. Asking about one window never moves another's look.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::request_follow::ArrangeAct;
use crate::platform::{Activation, ForeignWindow};

/// How long after an ask, and after the fallback, a window is looked at.
pub(in crate::app) const RESTORE_CHECK_DELAY: Duration = Duration::from_millis(250);

/// What a window was asked, and so which step table judges it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum CheckAct {
    Restore,
    Minimize,
}

/// What a look at a window found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct LookFacts {
    /// The handle still names the window.
    pub(in crate::app) alive: bool,
    pub(in crate::app) minimized: bool,
    /// The window is not visible.
    pub(in crate::app) hidden: bool,
    /// DWM cloaks the window.
    pub(in crate::app) cloaked: bool,
    /// Windows calls the window not responding.
    pub(in crate::app) hung: bool,
}

/// What a look leads to for a restore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum RestoreStep {
    /// The window is gone or back: nothing more.
    Done,
    /// Still minimized and never switched to for this click: switch to it now,
    /// and look once more.
    Switch,
    /// Still minimized after the fallback: say Windows blocks it.
    Blocked,
}

/// What a look leads to for a minimize.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum MinimizeStep {
    /// The window is minimized, gone, hidden or cloaked: nothing more.
    Done,
    /// Still up and the show-minimized never tried: try it now, and look once
    /// more.
    Fallback,
    /// Still up after the fallback: say Windows blocks it.
    Stuck,
    /// Still up and not responding: say so, since it acts once it recovers.
    Hung,
}

/// What a look leads to, by the act it judges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum CheckStep {
    Restore(RestoreStep),
    Minimize(MinimizeStep),
}

impl CheckStep {
    /// Whether the step tries a fallback, so the window is looked at again.
    fn looks_again(self) -> bool {
        matches!(self, CheckStep::Restore(RestoreStep::Switch) | CheckStep::Minimize(MinimizeStep::Fallback))
    }
}

/// What a step makes the app do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum CheckAction {
    /// Nothing: the window is as asked.
    Nothing,
    /// Switch to the window, the restore's fallback.
    SwitchBack,
    /// Post the show-minimized, the minimize's fallback.
    MinimizeFallback,
    /// Say the window refused `act`.
    SayRefused(ArrangeAct),
    /// Say the window is not responding to `act`.
    SayHung(ArrangeAct),
    /// Say the window stayed minimized after a restore.
    SayRestoreBlocked,
}

/// What `step` makes the app do.
pub(in crate::app) fn check_action(step: CheckStep) -> CheckAction {
    match step {
        CheckStep::Restore(RestoreStep::Done) | CheckStep::Minimize(MinimizeStep::Done) => CheckAction::Nothing,
        CheckStep::Restore(RestoreStep::Switch) => CheckAction::SwitchBack,
        CheckStep::Restore(RestoreStep::Blocked) => CheckAction::SayRestoreBlocked,
        CheckStep::Minimize(MinimizeStep::Fallback) => CheckAction::MinimizeFallback,
        CheckStep::Minimize(MinimizeStep::Stuck) => CheckAction::SayRefused(ArrangeAct::Minimize),
        CheckStep::Minimize(MinimizeStep::Hung) => CheckAction::SayHung(ArrangeAct::Minimize),
    }
}

impl CheckAction {
    /// Whether the window is remembered as refusing Hexway, so its menus say
    /// so and its close row is withdrawn. Never: a look that found a window
    /// slow or unmoved proves no refusal, and the window keeps its normal
    /// rows. Only every call of a request refused (`PostedNext::Report`) marks.
    pub(in crate::app) fn marks_refused(self) -> bool {
        false
    }
}

/// The next step for a restored window looked at, `switched` saying the
/// fallback has been tried for its click.
pub(in crate::app) fn restore_step(switched: bool, facts: LookFacts) -> RestoreStep {
    match (facts.alive && facts.minimized, switched) {
        (false, _) => RestoreStep::Done,
        (true, false) => RestoreStep::Switch,
        (true, true) => RestoreStep::Blocked,
    }
}

/// The next step for a minimized window looked at, `tried` saying the
/// show-minimized fallback has been tried for its ask.
pub(in crate::app) fn minimize_step(tried: bool, facts: LookFacts) -> MinimizeStep {
    let still_up = facts.alive && !facts.minimized && !facts.hidden && !facts.cloaked;
    match (still_up, facts.hung, tried) {
        (false, _, _) => MinimizeStep::Done,
        (true, true, _) => MinimizeStep::Hung,
        (true, false, false) => MinimizeStep::Fallback,
        (true, false, true) => MinimizeStep::Stuck,
    }
}

/// The next step for `act` on a window looked at.
fn check_step(act: CheckAct, tried: bool, facts: LookFacts) -> CheckStep {
    match act {
        CheckAct::Restore => CheckStep::Restore(restore_step(tried, facts)),
        CheckAct::Minimize => CheckStep::Minimize(minimize_step(tried, facts)),
    }
}

/// Whether an activation leaves a window to look at again, and if so whether
/// the fallback already ran: only a restore of a window run as administrator
/// does, whoever asked for it (a click, or a routine bringing its window
/// forward).
pub(in crate::app) fn restore_watch(activation: Activation) -> Option<bool> {
    match activation {
        Activation::Elevated { switched, .. } => Some(switched),
        Activation::Activated | Activation::NotTaken | Activation::Gone => None,
    }
}

/// A window waiting for its look.
#[derive(Clone, Copy, Debug)]
struct Waiting {
    window: ForeignWindow,
    act: CheckAct,
    /// The fallback has been tried for its ask.
    tried: bool,
    /// When it is looked at.
    due: Instant,
}

/// The windows waiting to be looked at, each with its own due time, and the
/// due time the one timer is running for.
#[derive(Clone, Debug, Default)]
pub(in crate::app) struct RestoreChecks {
    waiting: Vec<Waiting>,
    armed: Option<Instant>,
}

impl RestoreChecks {
    /// `window` was asked `act` at `now`; the fallback has run when `tried`. A
    /// turn before frees the window of it, whatever it was.
    pub(in crate::app) fn watch(&mut self, window: ForeignWindow, act: CheckAct, tried: bool, now: Instant) {
        self.waiting.retain(|waiting| waiting.window != window);
        self.waiting.push(Waiting { window, act, tried, due: now + RESTORE_CHECK_DELAY });
    }

    /// The due time the timer must be started for, or `None` when it already
    /// runs for the earliest one (or nothing waits). Starting it for a later
    /// window never postpones an earlier one.
    pub(in crate::app) fn arm_for(&mut self) -> Option<Instant> {
        let earliest = self.waiting.iter().map(|waiting| waiting.due).min();
        if earliest == self.armed {
            return None;
        }
        self.armed = earliest;
        earliest
    }

    /// The timer could not be started: ask for it again at the next chance.
    pub(in crate::app) fn timer_failed(&mut self) {
        self.armed = None;
    }

    /// The timer fired at `now`: look with `look` at every window whose time
    /// has come, and only those, and give each one's step. A window whose step
    /// tries a fallback waits again, marked tried and due `RESTORE_CHECK_DELAY`
    /// from now; the rest of the looked-at are done.
    pub(in crate::app) fn look(
        &mut self,
        now: Instant,
        mut look: impl FnMut(ForeignWindow) -> LookFacts,
    ) -> Vec<(ForeignWindow, CheckStep)> {
        self.armed = None;
        let mut steps = Vec::new();
        for waiting in std::mem::take(&mut self.waiting) {
            if waiting.due > now {
                self.waiting.push(waiting);
                continue;
            }
            let step = check_step(waiting.act, waiting.tried, look(waiting.window));
            if step.looks_again() {
                self.waiting.push(Waiting { tried: true, due: now + RESTORE_CHECK_DELAY, ..waiting });
            }
            steps.push((waiting.window, step));
        }
        steps
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        CheckAct, CheckAction, CheckStep, LookFacts, MinimizeStep, RESTORE_CHECK_DELAY, RestoreChecks, RestoreStep,
        check_action, minimize_step, restore_step, restore_watch,
    };
    use crate::app::windows::request_follow::ArrangeAct;
    use crate::platform::{Activation, ForeignWindow};
    use std::time::{Duration, Instant};

    const UP: LookFacts = LookFacts { alive: true, minimized: false, hidden: false, cloaked: false, hung: false };
    const MINIMIZED: LookFacts = LookFacts { minimized: true, ..UP };
    const BACK: LookFacts = UP;
    const GONE: LookFacts = LookFacts { alive: false, ..UP };
    const HIDDEN: LookFacts = LookFacts { hidden: true, ..UP };
    const CLOAKED: LookFacts = LookFacts { cloaked: true, ..UP };
    const HUNG: LookFacts = LookFacts { hung: true, ..UP };

    const SWITCH: CheckStep = CheckStep::Restore(RestoreStep::Switch);
    const BLOCKED: CheckStep = CheckStep::Restore(RestoreStep::Blocked);
    const RESTORED: CheckStep = CheckStep::Restore(RestoreStep::Done);
    const FALLBACK: CheckStep = CheckStep::Minimize(MinimizeStep::Fallback);
    const STUCK: CheckStep = CheckStep::Minimize(MinimizeStep::Stuck);
    const MINIMIZE_DONE: CheckStep = CheckStep::Minimize(MinimizeStep::Done);

    fn after(start: Instant, milliseconds: u64) -> Instant {
        start + Duration::from_millis(milliseconds)
    }

    #[test]
    fn a_window_gone_or_back_is_done_whether_or_not_it_was_switched_to() {
        for switched in [false, true] {
            assert_eq!(restore_step(switched, BACK), RestoreStep::Done);
            assert_eq!(restore_step(switched, GONE), RestoreStep::Done);
        }
    }

    #[test]
    fn a_window_still_minimized_is_switched_to_once_then_found_blocked() {
        assert_eq!(restore_step(false, MINIMIZED), RestoreStep::Switch);
        assert_eq!(restore_step(true, MINIMIZED), RestoreStep::Blocked);
    }

    #[test]
    fn a_window_minimized_gone_hidden_or_cloaked_is_done_whether_or_not_the_fallback_ran() {
        for tried in [false, true] {
            for facts in [MINIMIZED, GONE, HIDDEN, CLOAKED] {
                assert_eq!(minimize_step(tried, facts), MinimizeStep::Done, "{facts:?}");
            }
        }
    }

    #[test]
    fn a_window_still_up_gets_the_fallback_once_then_is_found_stuck() {
        assert_eq!(minimize_step(false, UP), MinimizeStep::Fallback);
        assert_eq!(minimize_step(true, UP), MinimizeStep::Stuck);
    }

    #[test]
    fn a_window_still_up_and_not_responding_is_said_so_without_the_fallback() {
        for tried in [false, true] {
            assert_eq!(minimize_step(tried, HUNG), MinimizeStep::Hung);
        }
        let hung_but_gone = LookFacts { hung: true, ..MINIMIZED };
        assert_eq!(minimize_step(false, hung_but_gone), MinimizeStep::Done, "a window that went needs no word");
    }

    #[test]
    fn every_step_leads_to_its_own_action_and_a_stuck_minimize_names_a_minimize() {
        assert_eq!(check_action(RESTORED), CheckAction::Nothing);
        assert_eq!(check_action(MINIMIZE_DONE), CheckAction::Nothing);
        assert_eq!(check_action(SWITCH), CheckAction::SwitchBack);
        assert_eq!(check_action(BLOCKED), CheckAction::SayRestoreBlocked);
        assert_eq!(check_action(FALLBACK), CheckAction::MinimizeFallback);
        assert_eq!(check_action(STUCK), CheckAction::SayRefused(ArrangeAct::Minimize));
        assert_eq!(
            check_action(CheckStep::Minimize(MinimizeStep::Hung)),
            CheckAction::SayHung(ArrangeAct::Minimize)
        );
    }

    #[test]
    fn a_look_never_marks_a_window_as_refusing() {
        for step in [
            RESTORED,
            SWITCH,
            BLOCKED,
            MINIMIZE_DONE,
            FALLBACK,
            STUCK,
            CheckStep::Minimize(MinimizeStep::Hung),
        ] {
            assert!(!check_action(step).marks_refused(), "{step:?}");
        }
    }

    #[test]
    fn only_a_restore_of_a_window_run_as_administrator_is_looked_at_again_whoever_asked() {
        assert_eq!(restore_watch(Activation::Elevated { taken: false, switched: true }), Some(true));
        assert_eq!(restore_watch(Activation::Elevated { taken: true, switched: false }), Some(false));
        for activation in [Activation::Activated, Activation::NotTaken, Activation::Gone] {
            assert_eq!(restore_watch(activation), None, "{activation:?}");
        }
    }

    #[test]
    fn the_fallback_is_tried_once_per_click_and_the_second_look_says_blocked() {
        let window = ForeignWindow::for_test(5, 40);
        let start = Instant::now();
        let mut checks = RestoreChecks::default();
        checks.watch(window, CheckAct::Restore, false, start);
        let first = after(start, 250);
        assert_eq!(checks.look(first, |_| MINIMIZED), [(window, SWITCH)]);
        assert_eq!(checks.arm_for(), Some(first + RESTORE_CHECK_DELAY), "looked at once more, a delay after the fallback");
        assert_eq!(checks.look(after(first, 250), |_| MINIMIZED), [(window, BLOCKED)]);
        assert_eq!(checks.arm_for(), None, "nothing waits");
    }

    #[test]
    fn a_window_that_came_back_ends_its_look_with_nothing_said() {
        let window = ForeignWindow::for_test(5, 40);
        let start = Instant::now();
        let mut checks = RestoreChecks::default();
        checks.watch(window, CheckAct::Restore, true, start);
        assert_eq!(checks.look(after(start, 250), |_| BACK), [(window, RESTORED)]);
        assert_eq!(checks.arm_for(), None);
    }

    #[test]
    fn a_window_switched_to_at_the_click_is_found_blocked_at_the_first_look() {
        let window = ForeignWindow::for_test(5, 40);
        let start = Instant::now();
        let mut checks = RestoreChecks::default();
        checks.watch(window, CheckAct::Restore, true, start);
        assert_eq!(checks.look(after(start, 250), |_| MINIMIZED), [(window, BLOCKED)]);
    }

    #[test]
    fn a_minimize_the_post_took_is_looked_at_once_and_done_when_the_window_went() {
        let window = ForeignWindow::for_test(5, 40);
        let start = Instant::now();
        let mut checks = RestoreChecks::default();
        checks.watch(window, CheckAct::Minimize, false, start);
        assert_eq!(checks.look(after(start, 250), |_| MINIMIZED), [(window, MINIMIZE_DONE)]);
        assert_eq!(checks.arm_for(), None, "nothing waits");
    }

    #[test]
    fn a_minimize_still_up_tries_the_fallback_then_looks_once_more_and_says_stuck() {
        let window = ForeignWindow::for_test(5, 40);
        let start = Instant::now();
        let mut checks = RestoreChecks::default();
        checks.watch(window, CheckAct::Minimize, false, start);
        let first = after(start, 250);
        assert_eq!(checks.look(first, |_| UP), [(window, FALLBACK)]);
        assert_eq!(checks.arm_for(), Some(first + RESTORE_CHECK_DELAY));
        assert_eq!(checks.look(after(first, 250), |_| UP), [(window, STUCK)]);
        assert_eq!(checks.arm_for(), None);
    }

    #[test]
    fn a_minimize_the_fallback_already_ran_for_is_stuck_at_the_first_look() {
        let window = ForeignWindow::for_test(5, 40);
        let start = Instant::now();
        let mut checks = RestoreChecks::default();
        checks.watch(window, CheckAct::Minimize, true, start);
        assert_eq!(checks.look(after(start, 250), |_| UP), [(window, STUCK)]);
    }

    #[test]
    fn a_minimize_that_took_effect_after_the_fallback_is_done_at_the_second_look() {
        let window = ForeignWindow::for_test(5, 40);
        let start = Instant::now();
        let mut checks = RestoreChecks::default();
        checks.watch(window, CheckAct::Minimize, false, start);
        let first = after(start, 250);
        assert_eq!(checks.look(first, |_| UP), [(window, FALLBACK)]);
        assert_eq!(checks.look(after(first, 250), |_| HIDDEN), [(window, MINIMIZE_DONE)]);
    }

    #[test]
    fn a_newer_act_replaces_an_older_one_on_the_same_window() {
        let window = ForeignWindow::for_test(5, 40);
        let start = Instant::now();
        let mut checks = RestoreChecks::default();
        checks.watch(window, CheckAct::Restore, false, start);
        checks.watch(window, CheckAct::Minimize, false, after(start, 100));
        assert!(checks.look(after(start, 250), |_| UP).is_empty(), "its new turn has not come");
        assert_eq!(checks.look(after(start, 350), |_| UP), [(window, FALLBACK)], "judged as a minimize now");
    }

    #[test]
    fn a_new_click_starts_the_window_over() {
        let window = ForeignWindow::for_test(5, 40);
        let start = Instant::now();
        let mut checks = RestoreChecks::default();
        checks.watch(window, CheckAct::Restore, true, start);
        checks.watch(window, CheckAct::Restore, false, after(start, 100));
        assert!(checks.look(after(start, 250), |_| MINIMIZED).is_empty(), "its new turn has not come");
        assert_eq!(checks.look(after(start, 350), |_| MINIMIZED), [(window, SWITCH)]);
    }

    #[test]
    fn each_window_keeps_its_own_time_and_a_later_click_never_postpones_an_earlier_one() {
        let (first, second) = (ForeignWindow::for_test(5, 40), ForeignWindow::for_test(6, 41));
        let start = Instant::now();
        let mut checks = RestoreChecks::default();
        checks.watch(first, CheckAct::Restore, false, start);
        assert_eq!(checks.arm_for(), Some(after(start, 250)));
        checks.watch(second, CheckAct::Minimize, false, after(start, 200));
        assert_eq!(checks.arm_for(), None, "the timer runs for the first already; arming does not restart it");
        let mut looked = Vec::new();
        let steps = checks.look(after(start, 250), |window| {
            looked.push(window);
            MINIMIZED
        });
        assert_eq!(steps, [(first, SWITCH)]);
        assert_eq!(looked, [first], "the second's time has not come, so it is not looked at");
        assert_eq!(checks.arm_for(), Some(after(start, 450)), "re-armed for the earliest left: the second's");
    }

    #[test]
    fn a_failed_timer_is_asked_for_again() {
        let mut checks = RestoreChecks::default();
        checks.watch(ForeignWindow::for_test(5, 40), CheckAct::Restore, false, Instant::now());
        assert!(checks.arm_for().is_some());
        assert_eq!(checks.arm_for(), None);
        checks.timer_failed();
        assert!(checks.arm_for().is_some(), "the next chance starts it");
    }
}
