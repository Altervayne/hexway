//! How a surface leaves: it hands the focus back first when it still holds
//! it, so the window under it is live from the exit's first frame; it stops
//! taking activation and lets clicks through; then it fades, a panel
//! settling back toward its bar, while nothing waits on it, and hides once
//! the fade has run (`exits`). Every exit under way is booked on the one exit
//! timer. Opened again mid-exit as the same kind, it turns back from where it
//! is; as another kind, its exit ends first. Chips, banners and rings fade out
//! in place, letting clicks through (`for_good`), and a window that is destroyed
//! rather than hidden is held until its fade has run (`book`). A display change,
//! a lost render device, or a new scale on an exiting window ends every exit at
//! once.

// Submodules.
mod book;
mod exits;
mod for_good;

pub(super) use book::ExitBook;

// -- Crate Imports --
use crate::render::{MotionScale, Presence, Timing};
use crate::ui::motion::SUBMENU;

/// A surface that leaves with an exit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SurfaceId {
    Start,
    /// The status window: the calendar, quick settings, media, the hidden
    /// icons' face.
    Status,
    /// The window list surface: the menus, the picker, a hive's forms.
    Flyout,
    /// Win+X's submenu, never activated, leaving with its menu.
    Submenu,
    /// The run chip, hidden once it has left.
    RunChip,
    /// A notice chip or a balloon banner leaving for good, by its serial:
    /// destroyed once it has left.
    Notice(u64),
    Balloon(u64),
    /// A quick ring that closed, by its serial, destroyed likewise.
    Ring(u64),
}

/// Where the foreground goes as a surface closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReturnTarget {
    /// Back to the window the surface opened over.
    Window,
    /// No window to go back to is known.
    Nowhere,
    /// Something else takes it at once: a launch, or another of Hexway's
    /// windows opening.
    HandedOver,
}

/// How a surface closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ClosePlan {
    /// Leave with the exit, the focus handed back first when owed.
    ExitAfterFocus { return_focus: bool },
    /// Hide at once.
    HideNow,
}

/// How a surface closes under `motion`, `still_foreground` or not, with the
/// foreground going to `return_target`. A surface that holds the foreground
/// with nowhere to give it hides at once, so Windows chooses as it always
/// did; with animations off every close is at once.
pub(super) fn close_plan(motion: MotionScale, still_foreground: bool, return_target: ReturnTarget) -> ClosePlan {
    match (motion, still_foreground, return_target) {
        (MotionScale::Off, _, _) | (_, true, ReturnTarget::Nowhere) => ClosePlan::HideNow,
        (_, true, ReturnTarget::Window) => ClosePlan::ExitAfterFocus { return_focus: true },
        (_, _, _) => ClosePlan::ExitAfterFocus { return_focus: false },
    }
}

/// One step of closing a window that holds the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CloseStep {
    /// Its submenu goes first: with its exit, or at once.
    Submenu,
    /// The focus goes back to the window it opened over.
    ReturnFocus,
    /// It leaves with its exit.
    Leave,
    Hide,
    /// Its presence goes to hidden too, so its next entry rises from the bar
    /// rather than turning back from full opacity.
    ClearPresence,
}

/// The steps that close a window, as `plan` says, the focus going back when
/// `give_focus_back` asks: the focus goes while the window still holds it,
/// so Windows never hands the foreground to whatever is next in between.
pub(super) fn close_steps(give_focus_back: bool, plan: ClosePlan) -> &'static [CloseStep] {
    use CloseStep::{ClearPresence, Hide, Leave, ReturnFocus};
    match plan {
        ClosePlan::ExitAfterFocus { return_focus: true } => &[ReturnFocus, Leave],
        ClosePlan::ExitAfterFocus { return_focus: false } => &[Leave],
        ClosePlan::HideNow if give_focus_back => &[ReturnFocus, Hide, ClearPresence],
        ClosePlan::HideNow => &[Hide, ClearPresence],
    }
}

/// One step of putting a surface away once it has left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HideStep {
    /// It takes clicks again, for its next open.
    TakeClicks,
    Hide,
    /// Its presence goes to hidden, so its next entry starts fresh.
    ClearPresence,
    /// Its layers go with it.
    ReleaseLayers,
}

/// The steps that put a surface away once it has left, its layers going too
/// when it `releases_layers`.
pub(super) fn hide_steps(releases_layers: bool) -> &'static [HideStep] {
    use HideStep::{ClearPresence, Hide, ReleaseLayers, TakeClicks};
    if releases_layers { &[TakeClicks, Hide, ClearPresence, ReleaseLayers] } else { &[TakeClicks, Hide, ClearPresence] }
}

/// How Win+X's submenu leaves: with its menu, over the menu's exit, or on
/// its own as a menu does; in place, either way.
pub(super) fn submenu_leave(menu_exit: Option<Timing>) -> Presence {
    Presence::FadeOut(menu_exit.unwrap_or(SUBMENU.exit))
}

/// How a surface still leaving opens again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReopenPlan {
    /// Turn the exit back, from where it is.
    Reverse,
    /// The window is wanted for something else: the exit ends first.
    FinishThenOpen,
}

/// How a window leaving as `exiting_kind` opens as `opening_kind`.
pub(super) fn reopen_plan<Kind: PartialEq>(exiting_kind: Kind, opening_kind: Kind) -> ReopenPlan {
    if exiting_kind == opening_kind { ReopenPlan::Reverse } else { ReopenPlan::FinishThenOpen }
}


// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        ClosePlan, CloseStep, HideStep, ReopenPlan, ReturnTarget, close_plan, close_steps, hide_steps, reopen_plan,
        submenu_leave,
    };
    use crate::render::{MotionScale, Presence};
    use crate::ui::motion::SUBMENU;

    #[test]
    fn the_focus_goes_back_first_when_owed_and_a_surface_with_nowhere_to_give_it_hides_at_once() {
        let exit = |return_focus| ClosePlan::ExitAfterFocus { return_focus };
        assert_eq!(close_plan(MotionScale::Full, true, ReturnTarget::Window), exit(true), "Esc, a bar press");
        assert_eq!(close_plan(MotionScale::Full, false, ReturnTarget::Window), exit(false), "a click away took it");
        assert_eq!(close_plan(MotionScale::Full, true, ReturnTarget::HandedOver), exit(false), "a launch takes it");
        assert_eq!(close_plan(MotionScale::Full, true, ReturnTarget::Nowhere), ClosePlan::HideNow);
        assert_eq!(close_plan(MotionScale::Full, false, ReturnTarget::Nowhere), exit(false));
        assert_eq!(close_plan(MotionScale::Reduced, true, ReturnTarget::Window), exit(true), "fades still run");
        for target in [ReturnTarget::Window, ReturnTarget::Nowhere, ReturnTarget::HandedOver] {
            assert_eq!(close_plan(MotionScale::Off, false, target), ClosePlan::HideNow, "animations off");
        }
    }

    #[test]
    fn a_window_gives_the_focus_back_before_it_leaves_or_hides() {
        use CloseStep::{ClearPresence, Hide, Leave, ReturnFocus};
        let exit = |return_focus| ClosePlan::ExitAfterFocus { return_focus };
        assert_eq!(close_steps(true, exit(true)), [ReturnFocus, Leave]);
        assert_eq!(close_steps(false, exit(false)), [Leave], "a choice hands it over");
        assert_eq!(close_steps(true, ClosePlan::HideNow), [ReturnFocus, Hide, ClearPresence], "animations off");
        assert_eq!(close_steps(false, ClosePlan::HideNow), [Hide, ClearPresence], "no opacity left behind");
    }

    #[test]
    fn a_surface_put_away_takes_clicks_again_before_it_hides() {
        use HideStep::{ClearPresence, Hide, ReleaseLayers, TakeClicks};
        assert_eq!(hide_steps(false), [TakeClicks, Hide, ClearPresence], "a menu, the run chip");
        assert_eq!(hide_steps(true), [TakeClicks, Hide, ClearPresence, ReleaseLayers], "the status window");
    }

    #[test]
    fn a_reopen_turns_the_same_kind_back_and_ends_another_s_exit_first() {
        assert_eq!(reopen_plan("start", "start"), ReopenPlan::Reverse);
        assert_eq!(reopen_plan("calendar", "media"), ReopenPlan::FinishThenOpen);
    }

    #[test]
    fn the_submenu_leaves_with_its_menu_s_exit_or_on_its_own_as_a_menu() {
        let panel = crate::ui::motion::PANEL.exit;
        assert_eq!(submenu_leave(Some(panel)), Presence::FadeOut(panel), "inside its menu's exit");
        assert_eq!(submenu_leave(None), Presence::FadeOut(SUBMENU.exit), "alone: 83 ms in place");
    }
}
