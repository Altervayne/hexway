//! Start's window through its exit, decided apart from setting it: dead to
//! input from the exit's first frame, live again on a reopen, and ready to
//! open once hidden.

// -- Crate Imports --
use super::AppState;

/// A step of Start's exit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ExitStep {
    Begin,
    /// Opened again mid-exit.
    Reverse,
    /// Hidden, at the exit's end or at once.
    Finish,
}

/// Start's window as a step of its exit leaves it: leaving, letting clicks
/// through, taking activation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StartExitFlags {
    pub(super) closing: bool,
    pub(super) click_through: bool,
    pub(super) activatable: bool,
}

impl StartExitFlags {
    /// Dead to input from the exit's first frame; live again on a reopen,
    /// and ready to open once hidden.
    pub(super) fn after(step: ExitStep) -> StartExitFlags {
        let leaving = step == ExitStep::Begin;
        StartExitFlags { closing: leaving, click_through: leaving, activatable: !leaving }
    }
}

/// Whether a key or a click on Start's window is Start's: only while it
/// shows and is not leaving.
pub(super) fn start_takes_input(visible: bool, closing: bool) -> bool {
    visible && !closing
}

impl AppState {
    /// Set Start's window as `step` of its exit leaves it; its activation
    /// only when it `activates`.
    pub(super) fn step_start_exit(&mut self, step: ExitStep, activates: bool) {
        let flags = StartExitFlags::after(step);
        self.start.closing = flags.closing;
        self.start.handle.set_click_through(flags.click_through);
        if activates {
            self.start.handle.set_activatable(flags.activatable);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ExitStep, StartExitFlags, start_takes_input};

    #[test]
    fn start_is_dead_to_input_only_while_it_leaves_and_live_again_on_a_reopen_or_once_hidden() {
        let live = StartExitFlags { closing: false, click_through: false, activatable: true };
        let leaving = StartExitFlags { closing: true, click_through: true, activatable: false };
        for (steps, flags) in [
            (vec![ExitStep::Begin], leaving),
            (vec![ExitStep::Begin, ExitStep::Reverse], live),
            (vec![ExitStep::Begin, ExitStep::Reverse, ExitStep::Begin], leaving),
            (vec![ExitStep::Begin, ExitStep::Finish], live),
            (vec![ExitStep::Finish], live),
        ] {
            let last = steps.last().copied().map(StartExitFlags::after);
            assert_eq!(last, Some(flags), "{steps:?}");
            let shown = steps.last() != Some(&ExitStep::Finish);
            assert_eq!(start_takes_input(shown, flags.closing), shown && !flags.closing, "{steps:?}");
        }
        assert!(start_takes_input(true, false), "open: keys and clicks are Start's");
        assert!(!start_takes_input(true, true), "leaving: dropped");
        assert!(!start_takes_input(false, false), "hidden: dropped");
    }
}
