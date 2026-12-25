//! Which window answers for another process's window: the dialog that holds
//! it, the window of its own it had in front last, or itself. Every read is
//! the window manager's own record, sent to no window.

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GW_ENABLEDPOPUP, GW_OWNER, GWL_STYLE, GetLastActivePopup, GetWindow, GetWindowLongPtrW, IsWindowVisible, WINDOW_STYLE, WS_DISABLED,
};

// -- Crate Imports --
use super::foreign_window::is_cloaked;

/// The style bits of `window`.
pub(super) fn style_of(window: HWND) -> WINDOW_STYLE {
    // SAFETY: reads the window's style bits, on any handle.
    WINDOW_STYLE(unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32)
}

/// Whether `window` takes no input, as while a modal dialog of its own is up.
pub(super) fn is_disabled(window: HWND) -> bool {
    style_of(window).contains(WS_DISABLED)
}

/// The owner of the window with handle bits `bits`, by its own, or `None`
/// when it has none: a dialog's is the window it was opened from.
pub fn owner_window(bits: isize) -> Option<isize> {
    // SAFETY: `GetWindow` takes any value and reads the window's owner.
    let owner = unsafe { GetWindow(HWND(bits as *mut core::ffi::c_void), GW_OWNER) }.ok()?;
    (!owner.0.is_null()).then_some(owner.0 as isize)
}

/// The dialog that holds `window`: `window` takes no input, and one of its
/// own windows is there to answer. Whichever of the two was in front last.
pub(super) fn dialog_of(window: HWND) -> Option<HWND> {
    if !is_disabled(window) {
        return None;
    }
    // SAFETY: reads which of the window's owned windows takes input.
    let popup = unsafe { GetWindow(window, GW_ENABLEDPOPUP) }.ok()?;
    answering(window, popup, |popup| !is_disabled(popup) && shows_with(window, popup))
}

/// `popup` when it is another window than `window` and `can_answer`.
fn answering(window: HWND, popup: HWND, can_answer: impl FnOnce(HWND) -> bool) -> Option<HWND> {
    (!popup.0.is_null() && popup != window && can_answer(popup)).then_some(popup)
}

/// The window that takes the front for `window`. While `window` is coming
/// back from minimized its own windows are still hidden with it, so the one it
/// had in front last counts all the same.
pub(super) fn window_to_front(window: HWND, coming_back: bool) -> HWND {
    // SAFETY: reads which of the window's owned windows was active last.
    let last = unsafe { GetLastActivePopup(window) };
    front_of(window, dialog_of(window), last, |last| coming_back || shows_with(window, last))
}

/// The `dialog` holding `window`; else the one it had in front `last` when it
/// `shows`; else `window`.
fn front_of(window: HWND, dialog: Option<HWND>, last: HWND, shows: impl FnOnce(HWND) -> bool) -> HWND {
    match dialog {
        Some(dialog) => dialog,
        None if !last.0.is_null() && last != window && shows(last) => last,
        None => window,
    }
}

/// Whether `popup` is visible and not cloaked, unless its owner `window` is
/// cloaked with it, as on another desktop.
fn shows_with(window: HWND, popup: HWND) -> bool {
    // SAFETY: reads the window's visibility on any handle.
    let visible = unsafe { IsWindowVisible(popup) }.as_bool();
    visible && (!is_cloaked(popup) || is_cloaked(window))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{answering, dialog_of, front_of, owner_window, window_to_front};
    use windows::Win32::Foundation::HWND;

    fn window(bits: isize) -> HWND {
        HWND(bits as *mut core::ffi::c_void)
    }

    #[test]
    fn a_dialog_takes_the_front_even_after_the_window_it_holds_took_it() {
        let (owner, dialog) = (window(4), window(9));
        let after_a_maximize = front_of(owner, Some(dialog), owner, |_| panic!("the dialog answers"));
        assert_eq!(after_a_maximize, dialog);
        assert_eq!(front_of(owner, Some(dialog), window(7), |_| true), dialog);
    }

    #[test]
    fn with_no_dialog_the_window_in_front_last_takes_it_only_when_it_shows() {
        let (owner, palette) = (window(4), window(7));
        assert_eq!(front_of(owner, None, palette, |_| true), palette);
        assert_eq!(front_of(owner, None, palette, |_| false), owner, "hidden or cloaked");
        for none in [owner, window(0)] {
            assert_eq!(front_of(owner, None, none, |_| true), owner);
        }
    }

    #[test]
    fn a_window_is_held_only_by_another_that_can_answer() {
        let (owner, dialog) = (window(4), window(9));
        assert_eq!(answering(owner, dialog, |_| true), Some(dialog));
        assert_eq!(answering(owner, dialog, |_| false), None, "disabled, hidden or cloaked");
        assert_eq!(answering(owner, owner, |_| true), None, "Windows names the window itself for none");
        assert_eq!(answering(owner, window(0), |_| true), None);
    }

    #[test]
    fn a_handle_of_no_window_has_no_dialog_and_answers_for_itself() {
        assert_eq!(dialog_of(window(0)), None);
        assert_eq!(owner_window(0), None);
        assert_eq!(window_to_front(window(0), false), window(0));
    }
}
