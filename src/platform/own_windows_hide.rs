//! Hiding every window of this thread at once, as the app ends: the bars,
//! Start, the popups, the overlays, the chips and the settings windows all
//! leave the screen before the app waits for its workers, so none shows
//! frozen, nor is said not to respond, while no message loop runs. They are
//! destroyed later, as the app's state drops.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, IsWindowVisible, SW_HIDE, ShowWindow};
use windows::core::BOOL;

/// Hide every visible top-level window this thread owns.
pub fn hide_own_windows() {
    unsafe extern "system" fn each(window: HWND, _: LPARAM) -> BOOL {
        // SAFETY: a window of this thread, handed by the enumeration; only
        // its visibility is read and changed.
        unsafe {
            if IsWindowVisible(window).as_bool() {
                let _ = ShowWindow(window, SW_HIDE);
            }
        }
        BOOL(1)
    }
    // SAFETY: enumerates this thread's own top-level windows; the callback
    // only hides the visible ones.
    unsafe {
        let _ = EnumThreadWindows(GetCurrentThreadId(), Some(each), LPARAM(0));
    }
}
