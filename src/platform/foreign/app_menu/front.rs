//! Whether another program's window is in front and its program knows it: the
//! front passes at once, the program hears of it a little later, and until
//! then it finds nothing of its own with the keyboard.

// -- Std Imports --
use std::mem::size_of;

// -- Windows Imports --
use windows::Win32::UI::WindowsAndMessaging::{GUITHREADINFO, GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId};

// -- Crate Imports --
use super::super::foreign_window::ForeignWindow;
use super::super::window_arrangement::{FRONT_WAIT, is_in_front, wait_while};

/// Wait until `window` is in front and its program took note, a moment at
/// most. Returns whether it came.
pub(super) fn wait_to_be_in_front(window: ForeignWindow) -> bool {
    wait_while(|| !has_front(window), FRONT_WAIT);
    has_front(window)
}

/// Whether `window`, or a window it owns, is in front and is the active one of
/// its own thread.
pub(super) fn has_front(window: ForeignWindow) -> bool {
    if !is_in_front(window.handle()) {
        return false;
    }
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    // SAFETY: reads which window is in front, its thread, and that thread's
    // own state into a record of the size it says.
    let read = unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        thread != 0 && GetGUIThreadInfo(thread, &mut info).is_ok()
    };
    read && !info.hwndActive.is_invalid()
}
