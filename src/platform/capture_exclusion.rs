//! Leaving a window out of screen captures, or putting it back in. A capture
//! tool that honours the flag (a remote desktop, a recorder, Hexway's own
//! grab) sees the desktop without the window while it is on. A screen tool's
//! overlay is in captures while it shows; another process's shown overlay is
//! found here, so a grab never freezes it.

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetWindowThreadProcessId, IsWindowVisible, SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE,
    WDA_NONE,
};

// -- Crate Imports --
use super::foreign::is_cloaked;
use super::window::Window;
use super::window_class::HEXWAY_WINDOW_CLASS_NAME;
use super::window_roles::OVERLAY_CAPTION;

/// Leave `window` out of screen captures when `left_out`, or let captures
/// hold it again. Returns whether Windows took it; one that cannot leave a
/// window out refuses.
pub fn set_capture_exclusion(window: &Window, left_out: bool) -> bool {
    let affinity = if left_out { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
    // SAFETY: a window this thread owns; the affinity is a plain flag on it.
    unsafe { SetWindowDisplayAffinity(window.handle().hwnd(), affinity) }.is_ok()
}

/// Whether a screen tool's overlay of another process shows on the desktop.
/// Every Hexway program makes its overlays alike (one class, one title), so
/// this finds those of the modules and the lone programs too.
pub fn other_overlay_shows() -> bool {
    // SAFETY: a call with no arguments that reads this process's id.
    let own = unsafe { GetCurrentProcessId() };
    let mut after: Option<HWND> = None;
    // SAFETY: a valid class and title; `after` is a window the search named.
    while let Ok(window) = unsafe { FindWindowExW(None, after, HEXWAY_WINDOW_CLASS_NAME, OVERLAY_CAPTION) } {
        after = Some(window);
        let mut owner = 0u32;
        // SAFETY: a window the search just named, and an out process id.
        let shown = unsafe {
            GetWindowThreadProcessId(window, Some(&mut owner));
            IsWindowVisible(window).as_bool()
        };
        if blocks_a_grab(owner, own, shown, is_cloaked(window)) {
            return true;
        }
    }
    false
}

/// Whether an overlay owned by process `owner` keeps process `own` from
/// grabbing: it is another's, shown, and not cloaked away.
fn blocks_a_grab(owner: u32, own: u32, shown: bool, cloaked: bool) -> bool {
    owner != own && shown && !cloaked
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{blocks_a_grab, set_capture_exclusion};
    use crate::platform::{ScreenRectangle, create_overlay_window};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE};

    #[test]
    fn the_exclusion_turns_on_and_off_and_reads_back() {
        let placement = ScreenRectangle { left: 0, top: 0, right: 2, bottom: 2 };
        let overlay = create_overlay_window(placement).expect("an overlay window");
        let window = overlay.handle().hwnd();
        let read = || {
            let mut affinity = 0u32;
            // SAFETY: a plain read of a window this thread made and never showed.
            unsafe { GetWindowDisplayAffinity(window, &mut affinity).expect("the affinity reads") };
            affinity
        };
        assert_eq!(read(), WDA_NONE.0, "born in captures");
        assert!(set_capture_exclusion(&overlay, true));
        assert_eq!(read(), WDA_EXCLUDEFROMCAPTURE.0);
        assert!(set_capture_exclusion(&overlay, false));
        assert_eq!(read(), WDA_NONE.0);
    }

    #[test]
    fn only_another_process_s_shown_overlay_keeps_a_grab_from_opening() {
        assert!(blocks_a_grab(7, 3, true, false), "another process, shown");
        assert!(!blocks_a_grab(3, 3, true, false), "this process's own: not this rule");
        assert!(!blocks_a_grab(7, 3, false, false), "hidden");
        assert!(!blocks_a_grab(7, 3, true, true), "cloaked away");
    }
}
