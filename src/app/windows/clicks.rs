//! What a click on a window button does, as a pure function of the button's
//! windows, what was in front at the press, the button and keys, and whether
//! this button's picker is open. A plain click restores and activates,
//! minimizes the window that was truly in front at the press, or opens the
//! picker for several. A minimized window Windows left in front is not truly
//! in front, so a click on it restores it. Ctrl+click cycles an app's
//! windows and never minimizes; middle-click and Shift+click open a new
//! window, and Ctrl+Shift+click opens one as administrator. With a Hexway
//! surface in front no window is active, so a click on the window that was
//! in front before the surface opened brings it back rather than minimizing
//! it; that window still orders the cycle. A second plain click inside the
//! double-click time after one that activated, minimized or launched does
//! nothing; a click on a launch still waiting for its window, past that time,
//! launches again.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::launch_pending::PendingLaunches;
use super::switch_rules::DoubleClickGuard;
use crate::platform::Foreground;
use crate::ui::WindowButtonHit;

/// Which button finished the click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ClickButton {
    Primary,
    Middle,
}

/// The click and the keys held at its release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct ClickInput {
    pub(in crate::app) button: ClickButton,
    pub(in crate::app) control: bool,
    pub(in crate::app) shift: bool,
}

/// What was in front at the press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct PressActive {
    /// The listed window truly in front; `None` behind a Hexway surface or
    /// when the window in front is minimized.
    pub(in crate::app) foreground: Option<isize>,
    /// The window in front, or behind a Hexway surface the one that was in
    /// front before it opened: what the cycle and the picker's mark follow.
    pub(in crate::app) previous: Option<isize>,
}

impl PressActive {
    /// What a press sees: `in_front` is the listed window in front, or `None`
    /// when a Hexway surface is (`surface_in_front`) or nothing listed is;
    /// `last_foreign` is the last window of another process in front.
    pub(in crate::app) fn sample(
        surface_in_front: bool,
        in_front: Option<isize>,
        last_foreign: Option<isize>,
    ) -> PressActive {
        if surface_in_front {
            PressActive {
                foreground: None,
                previous: last_foreign,
            }
        } else {
            PressActive {
                foreground: in_front,
                previous: in_front,
            }
        }
    }

    /// What a press sees with `front` in front: `is_listed` says whether a
    /// window has a button, `is_minimized` whether it is minimized, and
    /// `last_foreign` is the last window of another process in front. Windows
    /// can leave a window it just minimized in front when nothing else takes
    /// the foreground; that window still orders the cycle but is not truly in
    /// front, so a click restores it rather than minimizing it again.
    pub(in crate::app) fn from_foreground(
        front: Foreground,
        is_listed: impl Fn(isize) -> bool,
        is_minimized: impl Fn(isize) -> bool,
        last_foreign: Option<isize>,
    ) -> PressActive {
        match front {
            Foreground::Hexway => PressActive::sample(true, None, last_foreign),
            Foreground::Window(bits) if is_listed(bits) && is_minimized(bits) => PressActive {
                foreground: None,
                previous: Some(bits),
            },
            Foreground::Window(bits) => {
                PressActive::sample(false, is_listed(bits).then_some(bits), last_foreign)
            }
            Foreground::Nothing => PressActive::sample(false, None, last_foreign),
        }
    }
}

/// What was in front at a press on a window button of the bar `Bar`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct PressSample<Bar> {
    pub(in crate::app) bar: Bar,
    pub(in crate::app) hit: WindowButtonHit,
    pub(in crate::app) active: PressActive,
}

/// What a click finishing on `bar`'s `hit` reads as in front: what its own
/// press saw, else, with no press of its own, what `now` reads.
pub(in crate::app) fn click_active<Bar: PartialEq>(
    press: Option<PressSample<Bar>>,
    bar: &Bar,
    hit: WindowButtonHit,
    now: impl FnOnce() -> PressActive,
) -> PressActive {
    press
        .filter(|press| press.bar == *bar && press.hit == hit)
        .map_or_else(now, |press| press.active)
}

/// What the button holds and what is going on with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct ButtonState<'button> {
    /// Its windows in their stable order.
    pub(in crate::app) windows: &'button [isize],
    /// A launch from this button began within the double-click time: a plain
    /// click is a double-click's second and opens nothing more.
    pub(in crate::app) just_launched: bool,
    /// The last click on this button activated or minimized a window within
    /// the double-click time.
    pub(in crate::app) just_activated: bool,
    /// This button's picker is open.
    pub(in crate::app) picker_open: bool,
}

/// What a click on the button `key`, holding `windows`, meets at `now`: a
/// launch from it within the double-click time, its double-click guard, and
/// whether its picker is open.
pub(in crate::app) fn button_state<'button>(
    windows: &'button [isize],
    key: u64,
    (launches, guard): (&PendingLaunches, &DoubleClickGuard),
    picker_open: bool,
    (now, double_click): (Instant, Duration),
) -> ButtonState<'button> {
    ButtonState {
        windows,
        just_launched: launches.just_launched(key, now, double_click),
        just_activated: guard.holds(key, now, double_click),
        picker_open,
    }
}

/// What to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ClickAct {
    Nothing,
    /// Launch the pinned app, or a new window of the running one.
    Launch {
        elevated: bool,
    },
    Activate(isize),
    Minimize(isize),
    OpenPicker,
}

/// The act, and whether the open picker closes first (giving the focus back
/// to the window it was opened over when nothing else is activated).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct ClickPlan {
    pub(in crate::app) close_picker: bool,
    pub(in crate::app) act: ClickAct,
}

/// One step of carrying a plan out, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ClickStep {
    /// Spend the click's right to the foreground.
    Activate(isize),
    /// Hide the picker; with `give_focus_back` the focus returns to the
    /// window it opened over.
    HidePicker { give_focus_back: bool },
    /// Everything else the act asks, after the picker is gone.
    Act(ClickAct),
}

impl ClickStep {
    /// Whether the step arms the button's double-click guard: any switch or
    /// minimize it asks, whatever Windows then does.
    pub(in crate::app) fn arms_guard(self) -> bool {
        matches!(
            self,
            ClickStep::Activate(_) | ClickStep::Act(ClickAct::Minimize(_))
        )
    }
}

/// The steps of a plan in the order they run: an activation first, while the
/// right to the foreground is fresh, and only then the picker hides, so
/// Windows never hands the foreground to whatever is next in between.
pub(in crate::app) fn click_steps(plan: ClickPlan) -> Vec<ClickStep> {
    let mut steps = Vec::with_capacity(2);
    match plan.act {
        ClickAct::Activate(window) => {
            steps.push(ClickStep::Activate(window));
            if plan.close_picker {
                steps.push(ClickStep::HidePicker {
                    give_focus_back: false,
                });
            }
        }
        ClickAct::Nothing => {
            if plan.close_picker {
                steps.push(ClickStep::HidePicker {
                    give_focus_back: true,
                });
            }
        }
        act => {
            if plan.close_picker {
                steps.push(ClickStep::HidePicker {
                    give_focus_back: false,
                });
            }
            steps.push(ClickStep::Act(act));
        }
    }
    steps
}

/// Decide a click from what was in front at its press.
pub(in crate::app) fn decide_click(
    button: ButtonState<'_>,
    press: PressActive,
    input: ClickInput,
) -> ClickPlan {
    let close_picker = button.picker_open;
    let plan = |act| ClickPlan { close_picker, act };
    let new_window = input.button == ClickButton::Middle || input.shift;
    if new_window {
        return plan(ClickAct::Launch {
            elevated: input.control && input.shift,
        });
    }
    let windows = button.windows;
    if windows.is_empty() {
        return plan(if button.just_launched && !input.control {
            ClickAct::Nothing
        } else {
            ClickAct::Launch { elevated: false }
        });
    }
    if input.control {
        let after = press
            .previous
            .and_then(|previous| windows.iter().position(|bits| *bits == previous));
        let next = match after {
            Some(index) => windows[(index + 1) % windows.len()],
            None => windows[0],
        };
        return plan(ClickAct::Activate(next));
    }
    if button.just_activated {
        return plan(ClickAct::Nothing);
    }
    match windows {
        [only] if press.foreground == Some(*only) => plan(ClickAct::Minimize(*only)),
        [only] => plan(ClickAct::Activate(*only)),
        _ if button.picker_open => plan(ClickAct::Nothing),
        _ => plan(ClickAct::OpenPicker),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        ButtonState, ClickAct, ClickButton, ClickInput, ClickPlan, ClickStep, PressActive,
        PressSample, click_active, click_steps, decide_click,
    };
    use crate::platform::Foreground;
    use crate::ui::WindowButtonHit;

    /// A press with `window` truly in front.
    fn front(window: Option<isize>) -> PressActive {
        PressActive::sample(false, window, window)
    }

    const PLAIN: ClickInput = ClickInput {
        button: ClickButton::Primary,
        control: false,
        shift: false,
    };

    fn button(windows: &[isize]) -> ButtonState<'_> {
        ButtonState {
            windows,
            just_launched: false,
            just_activated: false,
            picker_open: false,
        }
    }

    #[test]
    fn one_window_activates_unless_it_was_active_at_the_press_then_minimizes() {
        assert_eq!(
            decide_click(button(&[7]), front(None), PLAIN).act,
            ClickAct::Activate(7)
        );
        assert_eq!(
            decide_click(button(&[7]), front(Some(9)), PLAIN).act,
            ClickAct::Activate(7)
        );
        assert_eq!(
            decide_click(button(&[7]), front(Some(7)), PLAIN).act,
            ClickAct::Minimize(7)
        );
    }

    #[test]
    fn a_second_click_after_an_activation_does_nothing() {
        let guarded = ButtonState {
            just_activated: true,
            ..button(&[7])
        };
        assert_eq!(
            decide_click(guarded, front(Some(7)), PLAIN).act,
            ClickAct::Nothing
        );
    }

    #[test]
    fn several_windows_open_the_picker_and_a_click_with_it_open_only_closes_it() {
        assert_eq!(
            decide_click(button(&[1, 2]), front(None), PLAIN).act,
            ClickAct::OpenPicker
        );
        let open = ButtonState {
            picker_open: true,
            ..button(&[1, 2])
        };
        let plan = decide_click(open, front(None), PLAIN);
        assert!(plan.close_picker);
        assert_eq!(plan.act, ClickAct::Nothing);
    }

    #[test]
    fn ctrl_cycles_after_the_active_window_and_never_minimizes() {
        let control = ClickInput {
            control: true,
            ..PLAIN
        };
        let windows = [1, 2, 3];
        assert_eq!(
            decide_click(button(&windows), front(Some(2)), control).act,
            ClickAct::Activate(3)
        );
        assert_eq!(
            decide_click(button(&windows), front(Some(3)), control).act,
            ClickAct::Activate(1)
        );
        assert_eq!(
            decide_click(button(&windows), front(None), control).act,
            ClickAct::Activate(1)
        );
        assert_eq!(
            decide_click(button(&[5]), front(Some(5)), control).act,
            ClickAct::Activate(5)
        );
    }

    #[test]
    fn middle_and_shift_open_a_new_window_and_ctrl_shift_as_administrator() {
        let middle = ClickInput {
            button: ClickButton::Middle,
            ..PLAIN
        };
        let shift = ClickInput {
            shift: true,
            ..PLAIN
        };
        let both = ClickInput {
            control: true,
            shift: true,
            ..PLAIN
        };
        for input in [middle, shift] {
            assert_eq!(
                decide_click(button(&[1]), front(Some(1)), input).act,
                ClickAct::Launch { elevated: false }
            );
        }
        assert_eq!(
            decide_click(button(&[1]), front(None), both).act,
            ClickAct::Launch { elevated: true }
        );
    }

    #[test]
    fn a_pinned_app_with_no_window_launches_on_every_click_but_a_double_clicks_second() {
        assert_eq!(
            decide_click(button(&[]), front(None), PLAIN).act,
            ClickAct::Launch { elevated: false },
            "a launch still waiting for its window launches again"
        );
        let starting = ButtonState {
            just_launched: true,
            ..button(&[])
        };
        assert_eq!(
            decide_click(starting, front(None), PLAIN).act,
            ClickAct::Nothing
        );
        let middle = ClickInput {
            button: ClickButton::Middle,
            ..PLAIN
        };
        assert_eq!(
            decide_click(starting, front(None), middle).act,
            ClickAct::Launch { elevated: false }
        );
        let control = ClickInput {
            control: true,
            ..PLAIN
        };
        assert_eq!(
            decide_click(starting, front(None), control).act,
            ClickAct::Launch { elevated: false }
        );
    }

    #[test]
    fn a_click_meets_a_launch_as_just_made_only_within_the_double_click_time() {
        use super::button_state;
        use crate::app::windows::launch_pending::PendingLaunches;
        use crate::app::windows::switch_rules::DoubleClickGuard;
        use std::time::{Duration, Instant};
        let start = Instant::now();
        let mut launches = PendingLaunches::default();
        launches.note(7, start);
        let mut guard = DoubleClickGuard::default();
        let double_click = Duration::from_millis(500);
        let at = |offset: Duration, guard: &DoubleClickGuard| {
            let state = button_state(&[], 7, (&launches, guard), false, (start + offset, double_click));
            decide_click(state, front(None), PLAIN).act
        };
        assert_eq!(at(Duration::from_millis(200), &guard), ClickAct::Nothing, "a double-click's second");
        assert!(launches.is_pending(7, start + Duration::from_secs(2)));
        assert_eq!(at(Duration::from_secs(2), &guard), ClickAct::Launch { elevated: false }, "launches again");
        guard.arm(7, start + Duration::from_secs(2));
        let state = button_state(&[3], 7, (&launches, &guard), true, (start + Duration::from_secs(2), double_click));
        assert!(state.just_activated && state.picker_open && !state.just_launched);
    }

    #[test]
    fn every_switch_or_minimize_a_click_asks_arms_the_guard() {
        assert!(ClickStep::Activate(4).arms_guard());
        assert!(ClickStep::Act(ClickAct::Minimize(4)).arms_guard());
        assert!(!ClickStep::Act(ClickAct::OpenPicker).arms_guard());
        assert!(!ClickStep::Act(ClickAct::Launch { elevated: false }).arms_guard());
        assert!(
            !ClickStep::HidePicker {
                give_focus_back: true
            }
            .arms_guard()
        );
    }

    #[test]
    fn a_press_reads_a_hexway_surface_as_no_window_in_front() {
        let listed = |bits: isize| bits != 8;
        let shown = |_: isize| false;
        let behind = PressActive::from_foreground(Foreground::Hexway, listed, shown, Some(7));
        assert_eq!(behind, PressActive::sample(true, None, Some(7)));
        let truly = PressActive::from_foreground(Foreground::Window(7), listed, shown, Some(7));
        assert_eq!(truly.foreground, Some(7));
        let unlisted = PressActive::from_foreground(Foreground::Window(8), listed, shown, Some(7));
        assert_eq!(unlisted, PressActive::default());
        let nothing = PressActive::from_foreground(Foreground::Nothing, listed, shown, Some(7));
        assert_eq!(nothing, PressActive::default());
    }

    #[test]
    fn a_minimized_window_left_in_front_restores_on_a_click_and_still_orders_the_cycle() {
        let listed = |bits: isize| bits != 8;
        let minimized = |_: isize| true;
        let left = PressActive::from_foreground(Foreground::Window(7), listed, minimized, Some(7));
        assert_eq!(left.foreground, None);
        assert_eq!(left.previous, Some(7));
        assert_eq!(decide_click(button(&[7]), left, PLAIN).act, ClickAct::Activate(7));
        let control = ClickInput {
            control: true,
            ..PLAIN
        };
        assert_eq!(decide_click(button(&[6, 7, 9]), left, control).act, ClickAct::Activate(9));
        let unlisted = PressActive::from_foreground(Foreground::Window(8), listed, minimized, Some(7));
        assert_eq!(unlisted, PressActive::default());
    }

    #[test]
    fn a_click_reads_what_its_own_press_saw() {
        let hit = WindowButtonHit::Slot(3);
        let seen = front(Some(7));
        let press = PressSample {
            bar: 1,
            hit,
            active: seen,
        };
        let later = || front(Some(9));
        assert_eq!(click_active(Some(press), &1, hit, later), seen);
        assert_eq!(click_active(Some(press), &2, hit, later), later());
        let other = WindowButtonHit::Slot(4);
        assert_eq!(click_active(Some(press), &1, other, later), later());
        assert_eq!(click_active(None, &1, hit, later), later());
    }

    #[test]
    fn behind_a_hexway_surface_a_click_brings_the_previous_window_back() {
        let behind_start = PressActive::sample(true, None, Some(7));
        assert_eq!(behind_start.foreground, None);
        assert_eq!(
            decide_click(button(&[7]), behind_start, PLAIN).act,
            ClickAct::Activate(7)
        );
        let truly_in_front = PressActive::sample(false, Some(7), Some(7));
        assert_eq!(
            decide_click(button(&[7]), truly_in_front, PLAIN).act,
            ClickAct::Minimize(7)
        );
    }

    #[test]
    fn behind_a_hexway_surface_ctrl_still_cycles_after_the_previous_window() {
        let control = ClickInput {
            control: true,
            ..PLAIN
        };
        let behind_picker = PressActive::sample(true, None, Some(2));
        let open = ButtonState {
            picker_open: true,
            ..button(&[1, 2, 3])
        };
        let plan = decide_click(open, behind_picker, control);
        assert!(plan.close_picker);
        assert_eq!(plan.act, ClickAct::Activate(3));
    }

    #[test]
    fn an_activation_runs_before_the_picker_hides_and_takes_the_focus_itself() {
        let plan = ClickPlan {
            close_picker: true,
            act: ClickAct::Activate(4),
        };
        assert_eq!(
            click_steps(plan),
            [
                ClickStep::Activate(4),
                ClickStep::HidePicker {
                    give_focus_back: false
                }
            ]
        );
        let dismissed = ClickPlan {
            close_picker: true,
            act: ClickAct::Nothing,
        };
        assert_eq!(
            click_steps(dismissed),
            [ClickStep::HidePicker {
                give_focus_back: true
            }]
        );
    }
}
