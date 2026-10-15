//! When the apps are asked to send their badges again. An app only sends
//! its overlay and progress again when its window hears
//! `TaskbarButtonCreated`, and only to the tray that is first then: at the
//! take, so badges set before it reach Hexway; at the retake after Explorer
//! restarted; and when Hexway's tray is raised again after Explorer's came
//! first, since the calls in that gap went to Explorer's. The last is asked
//! at most once per 30 s, a take or retake counting as an ask. Windows that
//! appear later need nothing: their own button's creation asks them. What
//! the hold asked decides it: a raise with a broadcast is a take or a
//! retake, a raise alone is a lease gap ending.

// -- Crate Imports --
use super::role::{REBROADCAST_SPACING, RoleAction};

/// How the apps are asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Replay {
    /// The first take: the book is empty and nothing is kept.
    Ask,
    /// Again: the book keeps what it holds for its grace, then drops what
    /// was not sent again.
    Again,
}

/// The asks made so far.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ReplayPlan {
    taken: bool,
    asked: Option<u64>,
}

impl ReplayPlan {
    /// The ask the hold's `actions` at `now` call for, once they are done.
    pub(crate) fn after(&mut self, actions: &[RoleAction], now: u64) -> Option<Replay> {
        if !actions.contains(&RoleAction::Raise) {
            return None;
        }
        let replay = if actions.contains(&RoleAction::Broadcast) {
            if std::mem::replace(&mut self.taken, true) { Replay::Again } else { Replay::Ask }
        } else {
            if self.asked.is_some_and(|at| now.saturating_sub(at) < REBROADCAST_SPACING) {
                return None;
            }
            Replay::Again
        };
        self.asked = Some(now);
        Some(replay)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Replay, ReplayPlan};
    use crate::tray::role::{REBROADCAST_SPACING, RoleAction};

    const TAKEN: [RoleAction; 3] = [RoleAction::Raise, RoleAction::Broadcast, RoleAction::ArmRechecks];

    #[test]
    fn the_take_asks_with_nothing_kept_and_a_retake_asks_again() {
        let mut plan = ReplayPlan::default();
        assert_eq!(plan.after(&TAKEN, 0), Some(Replay::Ask));
        assert_eq!(plan.after(&TAKEN, 10_000), Some(Replay::Again), "the retake after Explorer restarted");
        assert_eq!(plan.after(&TAKEN, 10_001), Some(Replay::Again), "a retake is never spaced");
    }

    #[test]
    fn a_raise_after_explorer_came_first_asks_again_at_most_every_thirty_seconds() {
        let mut plan = ReplayPlan::default();
        plan.after(&TAKEN, 0);
        let raised = [RoleAction::Raise, RoleAction::ArmRechecks];
        assert_eq!(plan.after(&raised, 600), None, "the take's own rechecks ask nothing more");
        assert_eq!(plan.after(&raised, REBROADCAST_SPACING), Some(Replay::Again));
        assert_eq!(plan.after(&[RoleAction::Raise], REBROADCAST_SPACING + 1), None);
        assert_eq!(plan.after(&[RoleAction::Raise], 2 * REBROADCAST_SPACING), Some(Replay::Again));
    }

    #[test]
    fn looks_that_raise_nothing_and_a_missed_icon_ask_nothing() {
        let mut plan = ReplayPlan::default();
        plan.after(&TAKEN, 0);
        for actions in [vec![RoleAction::ArmRechecks], vec![RoleAction::Broadcast], vec![RoleAction::ArmRetake(15_000)], vec![]] {
            assert_eq!(plan.after(&actions, 60_000), None, "{actions:?}");
        }
    }
}
