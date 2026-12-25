//! One of Hexway's own app windows read as another program's is: whether it
//! or a dialog of its own is in front, whether it is in sight, and what its
//! menu needs of it. Every read is the window manager's own record, and
//! nothing is sent to the window. Its thread is the one that reads it, so a
//! placement of it there has nothing to wait for, and moving to a screen of
//! another scale it keeps the size a person sees, not its pixels.

// -- Std Imports --
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

// -- Crate Imports --
use super::placed_watch::standing_frame;
use super::window_arrangement::is_in_front;
use super::window_dialogs::is_disabled;
use super::window_menu_state::{WindowMenuState, window_menu_state};
use crate::platform::monitor::ScreenRectangle;
use crate::platform::window::WindowHandle;
use crate::platform::window_state::window_state_mut;

/// How long a move across scales waits for the window's scale to follow.
const SCALE_WAIT: Duration = Duration::from_millis(250);

impl WindowHandle {
    /// Whether this window, or a dialog it owns, is in front.
    pub fn leads_front(self) -> bool {
        is_in_front(self.hwnd())
    }

    /// Whether the window shows: not hidden, minimized or on another desktop.
    pub fn is_in_sight(self) -> bool {
        standing_frame(self.hwnd().0 as isize).is_some()
    }

    /// This window as its menu reads it, or `None` once it is gone.
    pub fn menu_state(self) -> Option<WindowMenuState> {
        let state = window_menu_state(self.as_foreign()?)?;
        let fixed = window_state_mut(self.hwnd()).is_some_and(|state| state.fixed_size);
        // A dialog coming up holds it before the dialog itself shows.
        let held = state.held || is_disabled(self.hwnd());
        Some(answering_state(WindowMenuState { held, ..state }, fixed))
    }
}

/// `state` of a window whose own thread asks: it answers, whatever Windows
/// made of a long stretch of work, and one of a `fixed` size cannot be sized,
/// though its frame is the sizing one.
fn answering_state(state: WindowMenuState, fixed: bool) -> WindowMenuState {
    WindowMenuState { hung: false, can_size: state.can_size && !fixed, ..state }
}

/// How long to wait for the scale of `window` to follow a move. The move of a
/// window of the calling thread returns with its scale changed: a wait would
/// only hold up the thread that answers for it.
pub(super) fn scale_wait(window: HWND) -> Duration {
    if is_of_this_thread(window) { Duration::ZERO } else { SCALE_WAIT }
}

/// The width and height `window`, whose visible frame is `frame`, keeps on a
/// screen of `dpi`: a window of the calling thread the size a person sees, any
/// other its pixels.
pub(super) fn kept_size(window: HWND, frame: ScreenRectangle, dpi: u32) -> (i32, i32) {
    let size = (frame.width(), frame.height());
    if !is_of_this_thread(window) {
        return size;
    }
    // SAFETY: reads the scale of one of this thread's own windows.
    at_scale(size, unsafe { GetDpiForWindow(window) }, dpi)
}

/// `size` on a screen of `from` dots per inch, as large on one of `to`.
fn at_scale((width, height): (i32, i32), from: u32, to: u32) -> (i32, i32) {
    let scaled = |length: i32| {
        let (length, from, to) = (i64::from(length), i64::from(from), i64::from(to));
        ((length * to + from / 2) / from) as i32
    };
    if from == 0 || to == 0 { (width, height) } else { (scaled(width), scaled(height)) }
}

/// Whether the calling thread made `window`.
fn is_of_this_thread(window: HWND) -> bool {
    // SAFETY: reads which thread the window belongs to, on any handle, and
    // this thread's own number.
    unsafe { GetWindowThreadProcessId(window, None) == GetCurrentThreadId() }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SCALE_WAIT, answering_state, at_scale, kept_size, scale_wait};
    use crate::platform::{ScreenRectangle, WindowHandle};
    use crate::platform::foreign::WindowMenuState;
    use windows::Win32::Foundation::HWND;

    #[test]
    fn a_window_of_a_fixed_size_cannot_be_sized_and_one_of_this_thread_never_hangs() {
        let read = WindowMenuState { hung: true, can_size: true, can_minimize: true, ..WindowMenuState::default() };
        let well = WindowMenuState { hung: false, ..read };
        assert_eq!(answering_state(read, false), well);
        assert_eq!(answering_state(read, true), WindowMenuState { can_size: false, ..well });
        assert!(!answering_state(WindowMenuState { can_size: false, ..read }, false).can_size);
    }

    #[test]
    fn a_window_that_is_gone_has_no_menu_and_no_sight_and_only_anothers_scale_is_waited_for() {
        let gone = WindowHandle::for_test(0);
        assert_eq!(gone.menu_state(), None);
        assert!(!gone.is_in_sight());
        assert_eq!(scale_wait(HWND(core::ptr::null_mut())), SCALE_WAIT);
    }

    #[test]
    fn an_own_window_is_as_large_on_a_screen_of_another_scale_and_any_other_keeps_its_pixels() {
        assert_eq!(at_scale((1200, 800), 96, 144), (1800, 1200));
        assert_eq!(at_scale((1800, 1200), 144, 96), (1200, 800));
        assert_eq!(at_scale((1201, 801), 120, 120), (1201, 801));
        assert_eq!(at_scale((640, 480), 0, 96), (640, 480), "a window that is gone");
        let frame = ScreenRectangle { left: 10, top: 20, right: 650, bottom: 500 };
        assert_eq!(kept_size(HWND(core::ptr::null_mut()), frame, 192), (640, 480));
    }
}
