//! The answer to a click's `WM_MOUSEACTIVATE`. `WS_EX_NOACTIVATE` alone does
//! not hold while another of Hexway's own windows is in front: a click on a
//! bar would then take the foreground from Settings or a flyout. A window
//! that never activates answers `MA_NOACTIVATE`, so the click lands and the
//! window in front stays in front.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LRESULT};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, MA_NOACTIVATE, WS_EX_NOACTIVATE,
};

// -- Crate Imports --
use super::window_roles::WindowRole;
use super::window_state::window_role;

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

/// `MA_NOACTIVATE` for a window that never activates, or `None` for the
/// default answer.
pub(super) fn answer_mouse_activate(window: HWND) -> Option<LRESULT> {
    let role = window_role(window)?;
    // SAFETY: reads this thread's own window's extended style.
    let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) };
    let no_activate_style = style & WS_EX_NOACTIVATE.0 as isize != 0;
    never_activates(role, no_activate_style).then_some(LRESULT(MA_NOACTIVATE as isize))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::never_activates;
    use crate::platform::window_roles::WindowRole;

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
}
