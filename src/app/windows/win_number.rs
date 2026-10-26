//! What Win+number does to a window button, as Windows' own taskbar does it
//! (WK-4): a button not running launches; one running and not in front comes
//! forward; one window in front minimizes; several in front cycle on each
//! press. Win+Shift+number opens a new window, as administrator with Ctrl
//! too; Win+Ctrl+number cycles after the window in front; Win+Alt+number
//! opens the button's menu. A
//! number past the last button names no button and does nothing.

// -- Crate Imports --
use super::clicks::PressActive;

/// The keys held with a Win+number chord.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WinNumberInput {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
}

/// What the chord asks of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinNumberAct {
    Nothing,
    /// Open the button's menu.
    Menu,
    /// Launch the pinned app, or a new window of the running one, as
    /// administrator when `elevated`.
    LaunchNew { elevated: bool },
    Activate(isize),
    Minimize(isize),
}

/// Decide the chord from the button's windows, in their stable order, what was
/// in front when the chord was pressed, and the keys held. `front` is the
/// button's window truly in front, `recent` its most recently active one;
/// `just_launched` says a launch from the button began within the
/// double-click time, as a click reads it.
pub fn win_number_plan(
    windows: &[isize],
    just_launched: bool,
    press: PressActive,
    input: WinNumberInput,
    front: Option<isize>,
    recent: Option<isize>,
) -> WinNumberAct {
    if input.alt {
        return WinNumberAct::Menu;
    }
    if input.shift {
        return WinNumberAct::LaunchNew { elevated: input.control };
    }
    if windows.is_empty() {
        return if just_launched && !input.control {
            WinNumberAct::Nothing
        } else {
            WinNumberAct::LaunchNew { elevated: false }
        };
    }
    if input.control {
        let next = press
            .previous
            .filter(|previous| windows.contains(previous))
            .and_then(|previous| windows.iter().position(|bits| *bits == previous))
            .map_or(windows[0], |index| windows[(index + 1) % windows.len()]);
        return WinNumberAct::Activate(next);
    }
    match front {
        Some(only) if windows.len() == 1 && windows[0] == only => WinNumberAct::Minimize(only),
        None => WinNumberAct::Activate(recent.unwrap_or(windows[0])),
        Some(in_front) => {
            let next = windows
                .iter()
                .position(|bits| *bits == in_front)
                .map_or(windows[0], |index| windows[(index + 1) % windows.len()]);
            WinNumberAct::Activate(next)
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{WinNumberAct, WinNumberInput, win_number_plan};
    use crate::app::windows::clicks::PressActive;

    const PLAIN: WinNumberInput = WinNumberInput { shift: false, control: false, alt: false };

    fn front(window: Option<isize>) -> PressActive {
        PressActive::sample(false, window, window)
    }

    #[test]
    fn a_press_after_the_double_click_time_launches_again_while_the_first_still_waits() {
        use crate::app::windows::launch_pending::PendingLaunches;
        use std::time::{Duration, Instant};
        let start = Instant::now();
        let mut launches = PendingLaunches::default();
        launches.note(7, start);
        let double_click = Duration::from_millis(500);
        let plan = |at: Instant| win_number_plan(&[], launches.just_launched(7, at, double_click), front(None), PLAIN, None, None);
        assert_eq!(plan(start + Duration::from_millis(100)), WinNumberAct::Nothing, "a key bounce");
        let later = start + Duration::from_secs(2);
        assert!(launches.is_pending(7, later));
        assert_eq!(plan(later), WinNumberAct::LaunchNew { elevated: false }, "never absorbed for the whole wait");
    }

    #[test]
    fn not_running_launches_and_a_press_on_a_launch_just_made_waits() {
        assert_eq!(
            win_number_plan(&[], false, front(None), PLAIN, None, None),
            WinNumberAct::LaunchNew { elevated: false }
        );
        assert_eq!(
            win_number_plan(&[], true, front(None), PLAIN, None, None),
            WinNumberAct::Nothing
        );
        let control = WinNumberInput { control: true, ..PLAIN };
        assert_eq!(
            win_number_plan(&[], true, front(None), control, None, None),
            WinNumberAct::LaunchNew { elevated: false },
            "Ctrl alone never elevates"
        );
    }

    #[test]
    fn running_not_in_front_activates_the_recent_one_and_in_front_minimizes() {
        let windows = [7];
        assert_eq!(
            win_number_plan(&windows, false, front(None), PLAIN, None, Some(7)),
            WinNumberAct::Activate(7)
        );
        assert_eq!(
            win_number_plan(&windows, false, front(None), PLAIN, None, None),
            WinNumberAct::Activate(7)
        );
        assert_eq!(
            win_number_plan(&windows, false, front(Some(7)), PLAIN, Some(7), Some(7)),
            WinNumberAct::Minimize(7)
        );
    }

    #[test]
    fn several_windows_cycle_on_each_press_only_while_in_front() {
        let windows = [1, 2, 3];
        assert_eq!(
            win_number_plan(&windows, false, front(None), PLAIN, None, Some(2)),
            WinNumberAct::Activate(2),
            "not in front: the recent one comes"
        );
        assert_eq!(
            win_number_plan(&windows, false, front(Some(2)), PLAIN, Some(2), Some(2)),
            WinNumberAct::Activate(3)
        );
        assert_eq!(
            win_number_plan(&windows, false, front(Some(3)), PLAIN, Some(3), Some(3)),
            WinNumberAct::Activate(1),
            "the cycle wraps"
        );
        // A Hexway surface in front counts as not in front: the window that
        // was in front before it still orders the cycle.
        let behind_start = PressActive::sample(true, None, Some(2));
        assert_eq!(
            win_number_plan(&windows, false, behind_start, PLAIN, None, Some(2)),
            WinNumberAct::Activate(2)
        );
    }

    #[test]
    fn shift_opens_a_new_window_and_alt_the_menu_and_ctrl_cycles() {
        let shift = WinNumberInput { shift: true, ..PLAIN };
        let alt = WinNumberInput { alt: true, ..PLAIN };
        let control = WinNumberInput { control: true, ..PLAIN };
        let both = WinNumberInput { shift: true, control: true, alt: false };
        assert_eq!(
            win_number_plan(&[7], false, front(Some(7)), shift, Some(7), Some(7)),
            WinNumberAct::LaunchNew { elevated: false },
            "never the minimize"
        );
        assert_eq!(win_number_plan(&[7], false, front(None), alt, None, None), WinNumberAct::Menu);
        assert_eq!(
            win_number_plan(&[1, 2], false, front(Some(1)), control, Some(1), Some(1)),
            WinNumberAct::Activate(2)
        );
        assert_eq!(
            win_number_plan(&[1, 2], false, front(Some(2)), control, Some(2), Some(2)),
            WinNumberAct::Activate(1),
            "the cycle wraps"
        );
        assert_eq!(
            win_number_plan(&[1, 2], false, front(Some(9)), both, Some(9), Some(9)),
            WinNumberAct::LaunchNew { elevated: true },
            "Shift wins over Ctrl, and the two together open it as administrator"
        );
        assert_eq!(
            win_number_plan(&[], false, front(None), both, None, None),
            WinNumberAct::LaunchNew { elevated: true },
            "a pinned app not running too"
        );
    }
}
