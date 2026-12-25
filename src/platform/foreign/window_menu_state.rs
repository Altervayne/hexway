//! What a menu for another process's window needs of it: whether it fills its
//! screen, what its own frame lets a person do to it, and which of several
//! windows is on top. Every read is the window manager's own record, sent to
//! no window, so a hung app holds nothing up.

// -- Windows Imports --
use windows::Win32::UI::WindowsAndMessaging::{WINDOW_STYLE, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_THICKFRAME};

// -- Crate Imports --
use super::foreign_window::ForeignWindow;
use super::window_dialogs::{dialog_of, style_of};
use super::window_enumeration::top_level_handles;

/// The class of the ghost Windows shows in the place of a hung window.
const GHOST_CLASS: &str = "Ghost";

/// A window as its menu reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowMenuState {
    pub minimized: bool,
    pub maximized: bool,
    /// Windows calls it not responding.
    pub hung: bool,
    /// It is the picture Windows puts in the place of a hung window: Windows'
    /// own, whatever its app runs as.
    pub ghost: bool,
    /// A dialog of its own is up and waits for an answer.
    pub held: bool,
    /// Its frame offers to minimize, to maximize, and to be sized.
    pub can_minimize: bool,
    pub can_maximize: bool,
    pub can_size: bool,
}

/// `window` as its menu reads it, or `None` once it is gone.
pub fn window_menu_state(window: ForeignWindow) -> Option<WindowMenuState> {
    if !window.is_alive() {
        return None;
    }
    let flags = window.flags();
    let ghost = is_ghost(window);
    let hung = flags.hung || ghost;
    let held = dialog_of(window.handle()).is_some();
    let (minimized, maximized) = (flags.minimized, flags.maximized);
    Some(WindowMenuState { minimized, maximized, hung, ghost, held, ..frame_offers(style_of(window.handle())) })
}

/// Whether `window` is the ghost of a hung window.
pub fn is_ghost(window: ForeignWindow) -> bool {
    window.class_name() == GHOST_CLASS
}

/// What a frame of `style` offers.
fn frame_offers(style: WINDOW_STYLE) -> WindowMenuState {
    WindowMenuState {
        can_minimize: style.contains(WS_MINIMIZEBOX),
        can_maximize: style.contains(WS_MAXIMIZEBOX),
        can_size: style.contains(WS_THICKFRAME),
        ..WindowMenuState::default()
    }
}

/// The one of `windows` on top of the others, by its handle bits.
pub fn topmost_of(windows: &[isize]) -> Option<isize> {
    top_level_handles().into_iter().find(|bits| windows.contains(bits))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{WindowMenuState, frame_offers, topmost_of, window_menu_state};
    use crate::platform::ForeignWindow;
    use windows::Win32::UI::WindowsAndMessaging::{WINDOW_STYLE, WS_MINIMIZEBOX, WS_OVERLAPPEDWINDOW, WS_POPUP};

    #[test]
    fn a_frame_offers_what_its_boxes_and_its_border_do() {
        let all = frame_offers(WS_OVERLAPPEDWINDOW);
        assert!(all.can_minimize && all.can_maximize && all.can_size);
        let fixed = frame_offers(WS_POPUP | WS_MINIMIZEBOX);
        assert_eq!(fixed, WindowMenuState { can_minimize: true, ..WindowMenuState::default() });
        assert_eq!(frame_offers(WINDOW_STYLE(0)), WindowMenuState::default());
    }

    #[test]
    fn a_window_that_is_gone_has_no_menu_and_tops_nothing() {
        assert_eq!(window_menu_state(ForeignWindow::for_test(0, 1)), None);
        assert_eq!(topmost_of(&[]), None);
        assert_eq!(topmost_of(&[0]), None);
    }
}
