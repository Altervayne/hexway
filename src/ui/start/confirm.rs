//! The inline confirm for an action that cannot be undone (sign out, restart,
//! shut down): the choice expands in place into a question and two buttons.
//! It arms 300 ms after it opens and, when an Enter opened it or went down
//! before it armed, only once that Enter is up as well. Only an input that
//! began after it armed accepts it, so a held Enter, its auto-repeat, or the
//! second click of a double click cannot run it by accident.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::config::LayoutEdit;
use crate::ui::widget::QuickAction;

/// How long a confirm waits before it can be accepted.
const ARMING_DELAY: Duration = Duration::from_millis(300);

/// Where a confirm was opened from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ConfirmPlace {
    /// A row of the power menu.
    Menu(usize),
    /// A line of the results.
    Row(usize),
    /// A row of a context menu.
    Context(usize),
}

/// What an accepted confirm runs.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum ConfirmAction {
    Quick(QuickAction),
    Edit(LayoutEdit),
}

/// When a confirm, or an ask, may be accepted: 300 ms after it opened, and
/// only once an Enter that opened it or went down before then is up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct Arming {
    opened_at: Instant,
    /// An Enter that went down before it armed is still down.
    awaiting_enter_up: bool,
}

impl Arming {
    /// Start arming at `now`; `enter_down` when an Enter still held opened it.
    pub(in crate::ui) fn begin(now: Instant, enter_down: bool) -> Arming {
        Arming {
            opened_at: now,
            awaiting_enter_up: enter_down,
        }
    }

    /// Whether an input that began at `began` can accept it.
    pub(in crate::ui) fn is_armed(&self, began: Instant) -> bool {
        !self.awaiting_enter_up && began >= self.opened_at + ARMING_DELAY
    }

    /// Enter went down at `now`. Before it arms, that Enter has to come up
    /// again before anything accepts it.
    pub(in crate::ui) fn enter_pressed(&mut self, now: Instant) {
        if !self.is_armed(now) {
            self.awaiting_enter_up = true;
        }
    }

    /// Enter came up. Reports whether that changed anything.
    pub(in crate::ui) fn enter_released(&mut self) -> bool {
        std::mem::replace(&mut self.awaiting_enter_up, false)
    }

    /// When it arms, while it has not yet.
    pub(in crate::ui) fn arms_at(&self) -> Option<Instant> {
        let at = self.opened_at + ARMING_DELAY;
        (Instant::now() < at).then_some(at)
    }
}

/// An open confirm.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Confirm {
    pub(super) action: ConfirmAction,
    /// The button's verb: "Shut down".
    pub(super) verb: String,
    pub(super) question: String,
    pub(super) place: ConfirmPlace,
    arming: Arming,
}

impl Confirm {
    /// Open a confirm; `enter_down` when an Enter that is still held opened it.
    pub(super) fn open(
        action: ConfirmAction,
        verb: &str,
        question: &str,
        place: ConfirmPlace,
        enter_down: bool,
    ) -> Confirm {
        Confirm {
            action,
            verb: verb.to_owned(),
            question: question.to_owned(),
            place,
            arming: Arming::begin(Instant::now(), enter_down),
        }
    }

    /// Whether an input that began at `began` can accept it.
    pub(super) fn is_armed(&self, began: Instant) -> bool {
        self.arming.is_armed(began)
    }

    /// Enter went down at `now`.
    pub(super) fn enter_pressed(&mut self, now: Instant) {
        self.arming.enter_pressed(now);
    }

    /// Enter came up. Reports whether that changed anything.
    pub(super) fn enter_released(&mut self) -> bool {
        self.arming.enter_released()
    }

    /// When it arms, while it has not yet.
    pub(super) fn arms_at(&self) -> Option<Instant> {
        self.arming.arms_at()
    }

    /// Move the moment it opened back by `elapsed`, as if that much time had
    /// passed.
    #[cfg(test)]
    pub(super) fn age(&mut self, elapsed: Duration) {
        self.arming.opened_at -= elapsed;
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ARMING_DELAY, Confirm, ConfirmAction, ConfirmPlace};
    use crate::ui::widget::QuickAction;
    use std::time::Instant;

    #[test]
    fn a_confirm_arms_only_after_its_delay() {
        let confirm = Confirm::open(
            ConfirmAction::Quick(QuickAction::Lock),
            "Lock",
            "Lock?",
            ConfirmPlace::Menu(0),
            false,
        );
        let now = Instant::now();
        assert!(!confirm.is_armed(now - ARMING_DELAY));
        assert!(confirm.is_armed(now + ARMING_DELAY));
    }

    #[test]
    fn a_confirm_an_enter_opened_arms_only_once_that_enter_is_up() {
        let mut confirm = Confirm::open(
            ConfirmAction::Quick(QuickAction::Restart),
            "Restart",
            "Restart?",
            ConfirmPlace::Row(0),
            true,
        );
        let later = Instant::now() + ARMING_DELAY * 2;
        assert!(!confirm.is_armed(later));
        assert!(confirm.enter_released());
        assert!(!confirm.enter_released());
        assert!(confirm.is_armed(later));
    }
}
