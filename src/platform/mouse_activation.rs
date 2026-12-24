//! The answer to a click's `WM_MOUSEACTIVATE`, and the bars armed to take the
//! foreground. `WS_EX_NOACTIVATE` alone does not hold while another of
//! Hexway's own windows is in front: a click on a bar would then take the
//! foreground from Settings or a flyout. A window that never activates
//! answers `MA_NOACTIVATE`, so the click lands and the window in front stays
//! in front.
//!
//! While one of Windows' own shell surfaces is in front (the notification
//! center, a flyout, Windows' Start or Search), Windows refuses Hexway the
//! foreground, and it decides whether a click grants it before any message
//! reaches the bar, skipping a no-activate window. So the bars are armed
//! ahead of the click: as such a surface comes to the front, or the pointer
//! comes onto a bar with one in front, every bar loses its no-activate style,
//! and a click on one takes the foreground as a click on the taskbar does,
//! closing the surface. The arm goes as the press lands, as anything else
//! comes to the front, or as a bar becomes active with no click of its own
//! to explain it, which hands the focus back to the app.

// -- Std Imports --
use std::cell::Cell;

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumThreadWindows, GWL_EXSTYLE, GetWindowLongPtrW, MA_ACTIVATE, MA_NOACTIVATE, WS_EX_NOACTIVATE,
};
use windows::core::BOOL;

// -- Crate Imports --
use super::foreign::ShellSurfaceKind;
use super::input::click_trace::{trace_arm, trace_mouse_activate};
use super::window::WindowHandle;
use super::window_roles::WindowRole;
use super::window_state::{hexway_role, window_role};

/// The answer to one `WM_MOUSEACTIVATE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ClickAnswer {
    /// Take the foreground with the click.
    Activate,
    /// Leave the foreground where it is.
    NoActivate,
    /// What the default processing answers.
    Default,
}

/// What the bars' arm does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ArmStep {
    /// Arm every bar for this shell surface.
    Arm(ShellSurfaceKind),
    /// Give every bar its no-activate style back.
    Disarm,
    /// Leave the bars as they are.
    Keep,
}

/// What armed or disarmed the bars, as the click trace says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ArmCause {
    /// The window in front changed.
    Hook,
    /// The pointer came onto a bar.
    Hover,
    /// A press landed on a bar.
    Press,
    /// A bar became active with nothing to explain it.
    Unexplained,
}

thread_local! {
    /// The shell surface the bars are armed for, while they are.
    static ARMED: Cell<Option<ShellSurfaceKind>> = const { Cell::new(None) };
    /// The last window in front that was neither Hexway's nor a shell
    /// surface, by its handle bits.
    static BEFORE: Cell<Option<isize>> = const { Cell::new(None) };
    /// The surface a click on an armed bar took the foreground from, until
    /// its press lands.
    static CLICK_IN_FLIGHT: Cell<Option<ShellSurfaceKind>> = const { Cell::new(None) };
}

/// Whether a click on a window of `role` leaves the activation where it is.
/// A flyout is activated by the click that opens it, except while it is a
/// hover preview, which carries the no-activate style.
pub(super) fn never_activates(role: WindowRole, no_activate_style: bool) -> bool {
    match role {
        WindowRole::Bar
        | WindowRole::Chip
        | WindowRole::Outline
        | WindowRole::Mark
        | WindowRole::Drag
        | WindowRole::Shadow
        | WindowRole::Ring
        | WindowRole::Host => true,
        WindowRole::Flyout => no_activate_style,
        WindowRole::Popup | WindowRole::Settings | WindowRole::Overlay => false,
    }
}

/// The answer to a click on a window of `role` while the bars are `armed`:
/// a bar activates only while armed, an overlay always, so its keys arrive
/// there, and anything else answers as before.
pub(super) fn click_answer(role: WindowRole, no_activate_style: bool, armed: Option<ShellSurfaceKind>) -> ClickAnswer {
    if (role == WindowRole::Bar && armed.is_some()) || role == WindowRole::Overlay {
        ClickAnswer::Activate
    } else if never_activates(role, no_activate_style) {
        ClickAnswer::NoActivate
    } else {
        ClickAnswer::Default
    }
}

/// What the arm does with `front` in front while the bars are `armed`: arm
/// for a shell surface, disarm for anything else, and keep what already
/// holds.
pub(super) fn arm_step(armed: Option<ShellSurfaceKind>, front: Option<ShellSurfaceKind>) -> ArmStep {
    match (armed, front) {
        (_, Some(kind)) if armed != Some(kind) => ArmStep::Arm(kind),
        (Some(_), None) => ArmStep::Disarm,
        _ => ArmStep::Keep,
    }
}

/// A press on a bar: the surface it hands up (the one its click took the
/// foreground from, else the one the bars are armed for) and what the arm
/// does, which always leaves the bars disarmed.
pub(super) fn press_step(in_flight: Option<ShellSurfaceKind>, armed: Option<ShellSurfaceKind>) -> (Option<ShellSurfaceKind>, ArmStep) {
    let step = if armed.is_some() { ArmStep::Disarm } else { ArmStep::Keep };
    (in_flight.or(armed), step)
}

/// Whether a bar becoming active is explained: a click of its own is in
/// flight, or a mouse button is held.
pub(super) fn activation_explained(click_in_flight: bool, any_button_down: bool) -> bool {
    click_in_flight || any_button_down
}

/// Set or clear the no-activate style on every bar of this thread.
fn set_bars_activatable(activatable: bool) {
    unsafe extern "system" fn each(window: HWND, flag: LPARAM) -> BOOL {
        if hexway_role(window) == Some(WindowRole::Bar) {
            WindowHandle::from_raw(window).set_activatable(flag.0 != 0);
        }
        BOOL(1)
    }
    // SAFETY: enumerates this thread's own top-level windows; the callback
    // only reads their class and state and sets their extended style.
    unsafe {
        let _ = EnumThreadWindows(GetCurrentThreadId(), Some(each), LPARAM(isize::from(activatable)));
    }
}

/// Carry out `step`, for `cause`.
pub(super) fn apply_arm(step: ArmStep, cause: ArmCause) {
    let armed = match step {
        ArmStep::Keep => return,
        ArmStep::Arm(kind) => Some(kind),
        ArmStep::Disarm => None,
    };
    if ARMED.get() == armed {
        return;
    }
    ARMED.set(armed);
    set_bars_activatable(armed.is_some());
    trace_arm(armed, cause);
}

/// A new window came to the front: the bars arm for a shell surface and
/// disarm for anything else, and a window neither Hexway's nor a surface is
/// the one the focus goes back to. One of Hexway's own coming to the front
/// with a button held while armed is a click on a bar taking the
/// foreground, which may be heard before its `WM_MOUSEACTIVATE`: its surface
/// is kept for its press. Any other window ends a click in flight.
pub(in crate::platform) fn follow_foreground(window: HWND, ours: bool, surface: Option<ShellSurfaceKind>) {
    if ours && ARMED.get().is_some() && super::window_region::mouse_button_held() {
        CLICK_IN_FLIGHT.set(ARMED.get());
    } else if !ours {
        CLICK_IN_FLIGHT.set(None);
    }
    if !ours && surface.is_none() && !window.0.is_null() {
        BEFORE.set(Some(window.0 as isize));
    }
    apply_arm(arm_step(ARMED.get(), surface), ArmCause::Hook);
}

/// The pointer came onto `window`: a bar arms when a shell surface is in
/// front, and drops a stale arm when none is.
pub(super) fn follow_hover(window: HWND) {
    if window_role(window) == Some(WindowRole::Bar) {
        apply_arm(arm_step(ARMED.get(), super::foreign::front_shell_surface()), ArmCause::Hover);
    }
}

/// A bar was made while the bars are armed: it is armed too.
pub(super) fn arm_new_bar(window: HWND) {
    if ARMED.get().is_some() {
        WindowHandle::from_raw(window).set_activatable(true);
    }
}

/// A button went down on `window`: on a bar, the press hands up the surface
/// its click took the foreground from, and the bars disarm.
pub(super) fn settle_click_activation(window: HWND) -> Option<ShellSurfaceKind> {
    if window_role(window) != Some(WindowRole::Bar) {
        return None;
    }
    let (front, step) = press_step(CLICK_IN_FLIGHT.take(), ARMED.get());
    apply_arm(step, ArmCause::Press);
    front
}

/// A bar became the active window. Returns whether a click of its own or a
/// held button explains it; when nothing does, the bars disarm.
pub(super) fn bar_activated() -> bool {
    let explained = activation_explained(CLICK_IN_FLIGHT.get().is_some(), super::window_region::mouse_button_held());
    if !explained {
        apply_arm(ArmStep::Disarm, ArmCause::Unexplained);
    }
    explained
}

/// The last window in front that was neither Hexway's nor one of Windows'
/// shell surfaces, by its handle bits: where the focus goes back to.
pub fn window_before_shell() -> Option<isize> {
    BEFORE.get()
}

/// `MA_NOACTIVATE` for a window that never activates, `MA_ACTIVATE` for a bar
/// while the bars are armed and for an overlay, or `None` for the default
/// answer. The style is never touched here: Windows has already decided
/// whether the click takes the foreground.
pub(super) fn answer_mouse_activate(window: HWND) -> Option<LRESULT> {
    let role = window_role(window)?;
    // SAFETY: reads this thread's own window's extended style.
    let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) };
    let no_activate_style = style & WS_EX_NOACTIVATE.0 as isize != 0;
    let armed = ARMED.get();
    let answer = click_answer(role, no_activate_style, armed);
    if answer == ClickAnswer::Activate && role == WindowRole::Bar {
        CLICK_IN_FLIGHT.set(armed);
    }
    trace_mouse_activate(window, answer, armed);
    match answer {
        ClickAnswer::Activate => Some(LRESULT(MA_ACTIVATE as isize)),
        ClickAnswer::NoActivate => Some(LRESULT(MA_NOACTIVATE as isize)),
        ClickAnswer::Default => None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ArmStep, ClickAnswer, activation_explained, arm_step, click_answer, never_activates, press_step};
    use crate::platform::foreign::ShellSurfaceKind;
    use crate::platform::window_roles::WindowRole;

    const ROLES: [WindowRole; 12] = [
        WindowRole::Bar,
        WindowRole::Popup,
        WindowRole::Shadow,
        WindowRole::Drag,
        WindowRole::Chip,
        WindowRole::Flyout,
        WindowRole::Outline,
        WindowRole::Mark,
        WindowRole::Host,
        WindowRole::Settings,
        WindowRole::Overlay,
        WindowRole::Ring,
    ];
    const FRONTS: [Option<ShellSurfaceKind>; 5] = [
        None,
        Some(ShellSurfaceKind::NotificationsOrFlyout),
        Some(ShellSurfaceKind::ControlCenter),
        Some(ShellSurfaceKind::WindowsStart),
        Some(ShellSurfaceKind::Search),
    ];

    #[test]
    fn a_click_never_activates_the_strips_and_activates_start_settings_menus_and_overlays() {
        for role in [
            WindowRole::Bar,
            WindowRole::Chip,
            WindowRole::Outline,
            WindowRole::Mark,
            WindowRole::Drag,
            WindowRole::Shadow,
            WindowRole::Host,
            WindowRole::Ring,
        ] {
            assert!(never_activates(role, false), "{role:?}");
        }
        assert!(!never_activates(WindowRole::Popup, false));
        assert!(!never_activates(WindowRole::Settings, false));
        assert!(!never_activates(WindowRole::Overlay, false));
        assert!(!never_activates(WindowRole::Flyout, false));
        assert!(never_activates(WindowRole::Flyout, true), "a hover preview");
    }

    #[test]
    fn only_an_armed_bar_or_an_overlay_activates_and_every_other_answer_stands() {
        for role in ROLES {
            for armed in FRONTS {
                for style in [false, true] {
                    let before = if never_activates(role, style) { ClickAnswer::NoActivate } else { ClickAnswer::Default };
                    let activates = (role == WindowRole::Bar && armed.is_some()) || role == WindowRole::Overlay;
                    let wanted = if activates { ClickAnswer::Activate } else { before };
                    assert_eq!(click_answer(role, style, armed), wanted, "{role:?} armed {armed:?}, style {style}");
                }
            }
        }
        assert_eq!(click_answer(WindowRole::Bar, true, None), ClickAnswer::NoActivate, "a bar never activates unarmed");
        assert_eq!(click_answer(WindowRole::Overlay, false, None), ClickAnswer::Activate, "an overlay takes its keys");
    }

    #[test]
    fn a_surface_arms_anything_else_disarms_and_what_holds_is_kept() {
        for armed in FRONTS {
            for front in FRONTS {
                let wanted = match (armed, front) {
                    (_, Some(kind)) if armed != Some(kind) => ArmStep::Arm(kind),
                    (Some(_), None) => ArmStep::Disarm,
                    _ => ArmStep::Keep,
                };
                assert_eq!(arm_step(armed, front), wanted, "armed {armed:?}, front {front:?}");
            }
        }
        let center = Some(ShellSurfaceKind::NotificationsOrFlyout);
        assert_eq!(arm_step(None, center), ArmStep::Arm(ShellSurfaceKind::NotificationsOrFlyout));
        assert_eq!(arm_step(center, center), ArmStep::Keep);
        assert_eq!(arm_step(center, None), ArmStep::Disarm, "an app or Hexway came to the front");
        assert_eq!(arm_step(None, None), ArmStep::Keep);
    }

    #[test]
    fn an_arm_never_outlives_the_press_which_hands_up_the_surface_its_click_left() {
        for in_flight in FRONTS {
            for armed in FRONTS {
                let (front, step) = press_step(in_flight, armed);
                assert_eq!(front, in_flight.or(armed), "in flight {in_flight:?}, armed {armed:?}");
                let left = match step {
                    ArmStep::Arm(kind) => Some(kind),
                    ArmStep::Disarm => None,
                    ArmStep::Keep => armed,
                };
                assert_eq!(left, None, "in flight {in_flight:?}, armed {armed:?}: disarmed after the press");
            }
        }
    }

    #[test]
    fn a_bar_s_activation_is_explained_only_by_its_own_click_or_a_held_button() {
        assert!(activation_explained(true, false));
        assert!(activation_explained(false, true));
        assert!(activation_explained(true, true));
        assert!(!activation_explained(false, false), "nothing asked for it");
    }
}
