//! The answer to a click's `WM_MOUSEACTIVATE`. `WS_EX_NOACTIVATE` alone does
//! not hold while another of Hexway's own windows is in front: a click on a
//! bar would then take the foreground from Settings or a flyout. A window
//! that never activates answers `MA_NOACTIVATE`, so the click lands and the
//! window in front stays in front. A click on a bar while one of Windows' own
//! shell surfaces is in front (the notification center, a flyout, Windows'
//! Start or Search) activates the bar instead, as a click on the taskbar
//! does, so the surface goes and Hexway holds the foreground for what the
//! click does: the bar's no-activate style comes off for that click and goes
//! back at the next button going down or the next `WM_MOUSEACTIVATE`,
//! whichever comes first, so no later click steals the focus.

// -- Std Imports --
use std::cell::Cell;

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LRESULT};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, MA_ACTIVATE, MA_NOACTIVATE, WS_EX_NOACTIVATE,
};

// -- Crate Imports --
use super::foreign::{ShellSurfaceKind, front_shell_surface};
use super::input::click_trace::trace_mouse_activate;
use super::window::WindowHandle;
use super::window_roles::WindowRole;
use super::window_state::window_role;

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

/// A bar a click took the no-activate style off, by its handle bits, and
/// the shell surface that was in front then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct OwedStyle {
    pub(super) bar: isize,
    pub(super) front: ShellSurfaceKind,
}

thread_local! {
    /// The style owed back, until a button goes down or the next click asks.
    static OWED: Cell<Option<OwedStyle>> = const { Cell::new(None) };
}

/// Whether a click on a window of `role` leaves the activation where it is.
/// A flyout is activated by the click that opens it, except while it is a
/// hover preview, which carries the no-activate style.
pub(super) fn never_activates(role: WindowRole, no_activate_style: bool) -> bool {
    match role {
        WindowRole::Bar
        | WindowRole::Chip
        | WindowRole::Outline
        | WindowRole::Drag
        | WindowRole::Shadow
        | WindowRole::Host => true,
        WindowRole::Flyout => no_activate_style,
        WindowRole::Popup | WindowRole::Settings => false,
    }
}

/// Whether a click on a window of `role` takes the foreground from `front`:
/// only a bar's, and only from one of Windows' own shell surfaces.
pub(super) fn click_activates(role: WindowRole, front: Option<ShellSurfaceKind>) -> bool {
    role == WindowRole::Bar && front.is_some()
}

/// The answer to a click on a window of `role` with `front` in front: a bar
/// over a shell surface activates, and anything else answers as before.
pub(super) fn click_answer(role: WindowRole, no_activate_style: bool, front: Option<ShellSurfaceKind>) -> ClickAnswer {
    if click_activates(role, front) {
        ClickAnswer::Activate
    } else if never_activates(role, no_activate_style) {
        ClickAnswer::NoActivate
    } else {
        ClickAnswer::Default
    }
}

/// What `answer` on `window` leaves owed: the bar's style when it activates,
/// else nothing, whatever was owed before it.
pub(super) fn owed_after(answer: ClickAnswer, window: isize, front: Option<ShellSurfaceKind>) -> Option<OwedStyle> {
    match (answer, front) {
        (ClickAnswer::Activate, Some(front)) => Some(OwedStyle { bar: window, front }),
        _ => None,
    }
}

/// The surface a press on `window` hands up: the one in front when the click
/// activated that same bar.
pub(super) fn press_front(owed: Option<OwedStyle>, window: isize) -> Option<ShellSurfaceKind> {
    owed.filter(|owed| owed.bar == window).map(|owed| owed.front)
}

/// Put the owed style back on its bar. Returns what was owed.
fn put_back_owed() -> Option<OwedStyle> {
    let owed = OWED.take();
    if let Some(owed) = owed {
        WindowHandle::from_raw(HWND(owed.bar as *mut core::ffi::c_void)).set_activatable(false);
    }
    owed
}

/// A button went down on `window`: the owed style goes back, and the press
/// on the bar it was owed for learns the surface that was in front. Returns
/// whether a style went back, and that surface.
pub(super) fn settle_click_activation(window: HWND) -> (bool, Option<ShellSurfaceKind>) {
    let owed = put_back_owed();
    (owed.is_some(), press_front(owed, window.0 as isize))
}

/// `MA_NOACTIVATE` for a window that never activates, `MA_ACTIVATE` for a bar
/// clicked over a shell surface, or `None` for the default answer. A style
/// still owed goes back first, whatever the window.
pub(super) fn answer_mouse_activate(window: HWND) -> Option<LRESULT> {
    let put_back = put_back_owed().is_some();
    let role = window_role(window)?;
    // SAFETY: reads this thread's own window's extended style.
    let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) };
    let no_activate_style = style & WS_EX_NOACTIVATE.0 as isize != 0;
    let front = if role == WindowRole::Bar { front_shell_surface() } else { None };
    let answer = click_answer(role, no_activate_style, front);
    let owed = owed_after(answer, window.0 as isize, front);
    if owed.is_some() {
        WindowHandle::from_raw(window).set_activatable(true);
    }
    OWED.set(owed);
    trace_mouse_activate(window, (answer, front), (put_back, owed.is_some()));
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
    use super::{ClickAnswer, OwedStyle, click_activates, click_answer, never_activates, owed_after, press_front};
    use crate::platform::foreign::ShellSurfaceKind;
    use crate::platform::window_roles::WindowRole;

    const ROLES: [WindowRole; 9] = [
        WindowRole::Bar,
        WindowRole::Popup,
        WindowRole::Shadow,
        WindowRole::Drag,
        WindowRole::Chip,
        WindowRole::Flyout,
        WindowRole::Outline,
        WindowRole::Host,
        WindowRole::Settings,
    ];
    const FRONTS: [Option<ShellSurfaceKind>; 5] = [
        None,
        Some(ShellSurfaceKind::NotificationsOrFlyout),
        Some(ShellSurfaceKind::ControlCenter),
        Some(ShellSurfaceKind::WindowsStart),
        Some(ShellSurfaceKind::Search),
    ];

    #[test]
    fn a_click_never_activates_the_strips_and_activates_start_settings_and_menus() {
        for role in [
            WindowRole::Bar,
            WindowRole::Chip,
            WindowRole::Outline,
            WindowRole::Drag,
            WindowRole::Shadow,
            WindowRole::Host,
        ] {
            assert!(never_activates(role, false), "{role:?}");
        }
        assert!(!never_activates(WindowRole::Popup, false));
        assert!(!never_activates(WindowRole::Settings, false));
        assert!(!never_activates(WindowRole::Flyout, false));
        assert!(never_activates(WindowRole::Flyout, true), "a hover preview");
    }

    #[test]
    fn only_a_bar_clicked_over_a_shell_surface_activates_and_every_other_answer_stands() {
        for role in ROLES {
            for front in FRONTS {
                for style in [false, true] {
                    let activates = role == WindowRole::Bar && front.is_some();
                    assert_eq!(click_activates(role, front), activates, "{role:?} over {front:?}");
                    let before = if never_activates(role, style) { ClickAnswer::NoActivate } else { ClickAnswer::Default };
                    let wanted = if activates { ClickAnswer::Activate } else { before };
                    assert_eq!(click_answer(role, style, front), wanted, "{role:?} over {front:?}, style {style}");
                }
            }
        }
        assert_eq!(click_answer(WindowRole::Bar, true, None), ClickAnswer::NoActivate, "over an app, ours or nothing");
    }

    #[test]
    fn a_style_owed_never_outlives_the_next_answer_whatever_the_role() {
        let earlier = OwedStyle { bar: 7, front: ShellSurfaceKind::Search };
        for role in ROLES {
            for front in FRONTS {
                let answer = click_answer(role, false, front);
                let owed = owed_after(answer, 9, front);
                assert_ne!(owed, Some(earlier), "{role:?} over {front:?}");
                let wanted = (answer == ClickAnswer::Activate).then(|| OwedStyle { bar: 9, front: front.expect("a front") });
                assert_eq!(owed, wanted, "{role:?} over {front:?}");
            }
        }
    }

    #[test]
    fn only_the_press_on_the_bar_the_click_activated_learns_the_surface() {
        let owed = Some(OwedStyle { bar: 7, front: ShellSurfaceKind::NotificationsOrFlyout });
        assert_eq!(press_front(owed, 7), Some(ShellSurfaceKind::NotificationsOrFlyout));
        assert_eq!(press_front(owed, 8), None, "another window's press");
        assert_eq!(press_front(None, 7), None);
    }
}
