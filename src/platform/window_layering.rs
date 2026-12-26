//! Where a surface stands among the windows while it waits on another app:
//! moved without any change of order, or set just under another process's
//! window, which takes a top-most surface out of the top-most band when that
//! window is not top-most. A surface held open for an app's menu so never
//! rises above the menu; `move_to` puts it back on top once nothing holds it.

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GW_HWNDNEXT, GetWindow, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
};

// -- Crate Imports --
use super::monitor::ScreenRectangle;
use super::window::WindowHandle;

impl WindowHandle {
    /// The handle as a number, as the readers of any program's windows take it.
    pub fn bits(self) -> isize {
        self.hwnd().0 as isize
    }

    /// Move and size the window to `bounds` (physical screen pixels) without
    /// activating it or changing its place in the z-order.
    pub fn move_keeping_order(self, bounds: ScreenRectangle) {
        // SAFETY: a window owned by this thread, moved and sized only.
        unsafe {
            let _ = SetWindowPos(
                self.hwnd(),
                None,
                bounds.left,
                bounds.top,
                bounds.width(),
                bounds.height(),
                SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE,
            );
        }
    }

    /// Whether the window stands right under the window whose handle has
    /// `bits`.
    pub fn is_right_below(self, bits: isize) -> bool {
        // SAFETY: a plain query of the order; a handle that names no window
        // answers none.
        let next = unsafe { GetWindow(HWND(bits as *mut core::ffi::c_void), GW_HWNDNEXT) };
        next.is_ok_and(|next| next == self.hwnd())
    }

    /// Stand the window just under the window whose handle has `bits`, of
    /// any process, without moving or activating it.
    pub fn place_below(self, bits: isize) {
        // SAFETY: a window owned by this thread, ordered after another
        // handle; a handle that names no window leaves it where it is.
        unsafe {
            let _ = SetWindowPos(
                self.hwnd(),
                Some(HWND(bits as *mut core::ffi::c_void)),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER | SWP_NOACTIVATE,
            );
        }
    }
}
