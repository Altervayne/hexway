//! Bringing a window to the top of the z-order without activating it. Windows
//! ignores a raise from a process not in front, so the window comes forward
//! by each window over it that it overlaps going directly behind it instead,
//! the nearest first so they keep their own order. Never moved: windows that
//! stay on top, minimized windows, windows on another desktop, and Hexway's
//! own. Deciding which windows go is pure; the arranger makes the calls.

// -- Crate Imports --
use crate::platform::{
    ForeignWindow, QuietOutcome, ScreenRectangle, WindowSnapshot, snapshot_windows, stack_behind,
};

/// One window in the z-order as a lift reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct StackedWindow {
    pub(in crate::app) window: ForeignWindow,
    pub(in crate::app) frame: Option<ScreenRectangle>,
    pub(in crate::app) minimized: bool,
    pub(in crate::app) topmost: bool,
    pub(in crate::app) cloaked: bool,
}

impl StackedWindow {
    pub(in crate::app) fn of(snapshot: &WindowSnapshot) -> StackedWindow {
        StackedWindow {
            window: snapshot.window,
            frame: snapshot.frame,
            minimized: snapshot.minimized,
            topmost: snapshot.topmost,
            cloaked: snapshot.cloaked,
        }
    }
}

/// The windows over `target` in `stack` (top first) that go behind it,
/// nearest first, each directly behind `target` in turn. `own_process` is
/// Hexway's. A target that stays on top lowers nothing: a window put behind
/// it would stay on top too.
pub(in crate::app) fn windows_to_lower(
    stack: &[StackedWindow],
    target: ForeignWindow,
    own_process: u32,
) -> Vec<ForeignWindow> {
    let Some(at) = stack.iter().position(|stacked| stacked.window == target) else {
        return Vec::new();
    };
    let Some(frame) = stack[at].frame.filter(|_| !stack[at].topmost) else {
        return Vec::new();
    };
    // Only the tracked windows over it are known: a tool window or dialog
    // over it stays where it is. The windows that go down land directly
    // behind it, so their order against windows that did not move changes.
    stack[..at]
        .iter()
        .rev()
        .filter(|stacked| {
            !stacked.topmost
                && !stacked.minimized
                && !stacked.cloaked
                && stacked.window.process_id() != own_process
                && stacked.frame.is_some_and(|over| overlaps(over, frame))
        })
        .map(|stacked| stacked.window)
        .collect()
}

/// Lift `window` to the top of the windows that do not stay on top. Worker
/// only: each call waits for the thread of the window it lowers.
pub(in crate::app) fn lift_quietly(window: ForeignWindow) -> QuietOutcome {
    if !window.is_alive() {
        return QuietOutcome::Gone;
    }
    let stack: Vec<StackedWindow> = snapshot_windows().iter().map(StackedWindow::of).collect();
    for over in windows_to_lower(&stack, window, std::process::id()) {
        let _ = stack_behind(over, window);
    }
    QuietOutcome::Done
}

fn overlaps(first: ScreenRectangle, second: ScreenRectangle) -> bool {
    first.left < second.right
        && second.left < first.right
        && first.top < second.bottom
        && second.top < first.bottom
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{StackedWindow, windows_to_lower};
    use crate::platform::{ForeignWindow, ScreenRectangle};

    const OWN: u32 = 99;

    fn stacked(bits: isize, left: i32) -> StackedWindow {
        StackedWindow {
            window: ForeignWindow::for_test(bits, 5),
            frame: Some(ScreenRectangle {
                left,
                top: 0,
                right: left + 400,
                bottom: 300,
            }),
            minimized: false,
            topmost: false,
            cloaked: false,
        }
    }

    fn window(bits: isize) -> ForeignWindow {
        ForeignWindow::for_test(bits, 5)
    }

    #[test]
    fn the_windows_over_it_go_behind_it_nearest_first_and_none_below_it_moves() {
        let stack = [
            stacked(1, 0),
            stacked(2, 100),
            stacked(3, 200),
            stacked(4, 0),
        ];
        assert_eq!(
            windows_to_lower(&stack, window(3), OWN),
            [window(2), window(1)],
            "each goes directly behind it, so 1 still ends over 2"
        );
        assert!(windows_to_lower(&stack, window(1), OWN).is_empty());
        assert!(
            windows_to_lower(&stack, window(8), OWN).is_empty(),
            "a window no longer listed lifts nothing"
        );
    }

    #[test]
    fn on_top_minimized_away_apart_and_hexways_own_windows_never_move() {
        let mut stack = vec![
            stacked(1, 0),
            stacked(2, 0),
            stacked(3, 0),
            stacked(4, 0),
            stacked(5, 2000),
            stacked(6, 0),
            stacked(7, 0),
        ];
        stack[0].topmost = true;
        stack[1].minimized = true;
        stack[2].cloaked = true;
        stack[3].window = ForeignWindow::for_test(4, OWN);
        assert_eq!(
            windows_to_lower(&stack, window(7), OWN),
            [window(6)],
            "5 does not cover it; only 6 does"
        );
    }
    #[test]
    fn a_window_above_or_below_it_overlaps_only_when_their_edges_cross() {
        let at = |bits: isize, top: i32| StackedWindow {
            frame: Some(ScreenRectangle {
                left: 0,
                top,
                right: 400,
                bottom: top + 300,
            }),
            ..stacked(bits, 0)
        };
        let stack = [at(1, 300), at(2, 299), at(3, -300), at(4, -299), at(5, 0)];
        assert_eq!(
            windows_to_lower(&stack, window(5), OWN),
            [window(4), window(2)],
            "a window touching its top or bottom edge does not cover it"
        );
    }

    #[test]
    fn a_target_that_stays_on_top_lowers_nothing() {
        let mut stack = vec![stacked(1, 0), stacked(2, 0)];
        stack[1].topmost = true;
        assert!(windows_to_lower(&stack, window(2), OWN).is_empty());
    }
}
