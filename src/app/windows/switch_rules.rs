//! What Hexway remembers of its own switches, apart from any window. A
//! button's double-click guard arms on every switch or minimize a click on it
//! asks, whatever Windows then does, so the second click of a double-click
//! never undoes the first. A switch counts as refused only when Windows
//! flashes that window soon after it was asked: the call's own answer comes
//! before the foreground moves, so nothing read at once can say.

// -- Std Imports --
use std::time::{Duration, Instant};

/// How soon after Hexway's own switch a flash from the same window counts as
/// Windows refusing the switch rather than the app asking for attention.
pub(in crate::app) const REFUSED_SWITCH_WINDOW: Duration = Duration::from_millis(500);

/// The last button a click switched or minimized from, and when.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct DoubleClickGuard {
    last: Option<(u64, Instant)>,
}

impl DoubleClickGuard {
    /// A click on the button `key` asked a switch or a minimize at `now`.
    pub(in crate::app) fn arm(&mut self, key: u64, now: Instant) {
        self.last = Some((key, now));
    }

    /// Whether a click on `key` at `now` is the second of a double-click
    /// that `span` long allows.
    pub(in crate::app) fn holds(&self, key: u64, now: Instant, span: Duration) -> bool {
        self.last
            .is_some_and(|(last, at)| last == key && now.saturating_duration_since(at) < span)
    }
}

/// A switch Hexway asked for: the window and when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct SwitchAttempt {
    window: isize,
    at: Instant,
}

impl SwitchAttempt {
    pub(in crate::app) fn new(window: isize, at: Instant) -> SwitchAttempt {
        SwitchAttempt { window, at }
    }

    /// Whether `window` flashing at `now` is Windows refusing this switch.
    pub(in crate::app) fn is_refused_by_flash(&self, window: isize, now: Instant) -> bool {
        window == self.window && now.saturating_duration_since(self.at) < REFUSED_SWITCH_WINDOW
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DoubleClickGuard, REFUSED_SWITCH_WINDOW, SwitchAttempt};
    use std::time::{Duration, Instant};

    const SPAN: Duration = Duration::from_millis(500);

    #[test]
    fn the_guard_holds_the_same_button_inside_the_double_click_time() {
        let start = Instant::now();
        let mut guard = DoubleClickGuard::default();
        assert!(!guard.holds(1, start, SPAN));
        guard.arm(1, start);
        assert!(guard.holds(1, start + Duration::from_millis(200), SPAN));
        assert!(!guard.holds(2, start + Duration::from_millis(200), SPAN));
        assert!(!guard.holds(1, start + SPAN, SPAN));
    }

    #[test]
    fn only_a_flash_of_the_same_window_soon_after_is_a_refusal() {
        let start = Instant::now();
        let attempt = SwitchAttempt::new(5, start);
        assert!(attempt.is_refused_by_flash(5, start + Duration::from_millis(120)));
        assert!(!attempt.is_refused_by_flash(6, start + Duration::from_millis(120)));
        assert!(!attempt.is_refused_by_flash(5, start + REFUSED_SWITCH_WINDOW));
    }
}
