//! The second look at fullscreen windows: a game often reaches its
//! fullscreen frame only after it came forward or was restored, and no event
//! says so. A window coming forward, minimizing or coming back, a change set
//! that overflowed, and Start closing arm one host timer; another such change
//! before it fires starts its wait again, so a burst asks for one look. A
//! look that is lost costs nothing: the next change of windows decides
//! again.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use crate::platform::{BandCause, TimerId, WindowChange, WindowHandle};

/// The one-shot host timer of the second look, and its wait.
const FULLSCREEN_SETTLE_TIMER: TimerId = TimerId(65);
const FULLSCREEN_SETTLE: Duration = Duration::from_millis(500);

/// Whether a batch of window changes asks for a second look: a window came
/// forward (`came_forward`) or was marked so, a window was minimized or
/// restored, or the set `overflowed` and lost its marks.
fn asks_second_look(marks: &[(isize, WindowChange)], overflowed: bool, came_forward: bool) -> bool {
    overflowed
        || came_forward
        || marks
            .iter()
            .any(|(_, change)| change.contains(WindowChange::ACTIVATED) || change.contains(WindowChange::MINIMIZED))
}

impl AppState {
    /// Arm the second look when a batch of window changes asks for one (see
    /// `asks_second_look`).
    pub(in crate::app::state) fn arm_fullscreen_settle_for(
        &self,
        marks: &[(isize, WindowChange)],
        overflowed: bool,
        came_forward: bool,
    ) {
        if asks_second_look(marks, overflowed, came_forward) {
            self.arm_fullscreen_settle();
        }
    }

    /// Arm the second look; armed again, its wait starts over.
    pub(in crate::app::state) fn arm_fullscreen_settle(&self) {
        if let Err(error) = self.host.handle().start_interval_timer(FULLSCREEN_SETTLE_TIMER, FULLSCREEN_SETTLE) {
            eprintln!("hexway: the second look at fullscreen windows could not be timed: {error}");
        }
    }

    /// The second look on `window`, when `timer` is it: every bar decides
    /// again. Returns whether `timer` was the second look's.
    pub(in crate::app::state) fn on_fullscreen_settle_timer(&mut self, window: WindowHandle, timer: TimerId) -> bool {
        if timer != FULLSCREEN_SETTLE_TIMER || window != self.host.handle() {
            return false;
        }
        window.stop_timer(FULLSCREEN_SETTLE_TIMER);
        self.follow_fullscreen(BandCause::WindowsChanged);
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::asks_second_look;
    use crate::platform::WindowChange;

    #[test]
    fn only_a_window_coming_forward_minimizing_or_coming_back_asks_for_a_second_look() {
        assert!(asks_second_look(&[(7, WindowChange::ACTIVATED)], false, false));
        assert!(asks_second_look(&[(7, WindowChange::MINIMIZED)], false, false), "minimized or restored");
        assert!(asks_second_look(&[(5, WindowChange::REDRAWN), (7, WindowChange::ACTIVATED)], false, false));
        for change in [
            WindowChange::CREATED,
            WindowChange::DESTROYED,
            WindowChange::REDRAWN,
            WindowChange::CLOAKED,
            WindowChange::MOVE_SIZE_STARTED,
            WindowChange::MOVE_SIZE_ENDED,
        ] {
            assert!(!asks_second_look(&[(7, change)], false, false), "{change:?}");
        }
        assert!(!asks_second_look(&[], false, false));
    }

    #[test]
    fn an_overflowed_set_or_a_window_come_forward_asks_for_a_second_look_without_marks() {
        assert!(asks_second_look(&[], true, false), "the set overflowed and lost its marks");
        assert!(asks_second_look(&[], false, true), "a window came forward");
    }
}
