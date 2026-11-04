//! Stepping aside for a fullscreen window, screen by screen. The shell says
//! only that some window went fullscreen, so a bar steps aside, to the bottom
//! of the z-order, only while the window in front covers its own screen; bars
//! on the other screens stay. A window its app marked fullscreen through the
//! taskbar list counts while it is in front on the bar's screen, whatever it
//! covers. The rule is checked again whenever the window in front changes,
//! and every bar rejoins the topmost band when the shell says the fullscreen
//! window closed. A window of this process never counts: a screen tool's
//! overlay covers its screen and takes the foreground, and is no fullscreen
//! app.

// -- Std Imports --
use std::cell::{Cell, RefCell};

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    GetDesktopWindow, GetForegroundWindow, GetShellWindow, GetWindowRect, HWND_BOTTOM,
    HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
};

// -- Crate Imports --
use super::foreign::process_of;
use super::monitor::ScreenRectangle;
use super::window::WindowHandle;
use super::window_state::window_state_mut;

thread_local! {
    /// Set from the shell's report that a fullscreen window opened until it
    /// reports that the window closed.
    static FULLSCREEN_OPEN: Cell<bool> = const { Cell::new(false) };
    /// The windows their apps marked fullscreen, by their bits.
    static MARKED: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
}

/// The windows their apps marked fullscreen are `windows`, by their bits.
pub fn set_marked_fullscreen(windows: Vec<isize>) {
    MARKED.with(|marked| *marked.borrow_mut() = windows);
}

/// The shell reported a fullscreen window opening (`open`) or closing.
pub(super) fn note_fullscreen(open: bool) {
    FULLSCREEN_OPEN.with(|fullscreen_open| fullscreen_open.set(open));
    crate::platform::win_key::note_fullscreen_front(open);
}

/// Put `window` aside while a fullscreen window covers its screen, and back
/// in the topmost band otherwise. Returns whether it is aside. The z-order
/// changes only when that changed.
pub fn follow_fullscreen(window: WindowHandle) -> bool {
    let raw = window.hwnd();
    let aside = (FULLSCREEN_OPEN.with(Cell::get) && foreground_covers_screen_of(raw)) || marked_in_front_on_screen_of(raw);
    let changed = window_state_mut(raw).is_some_and(|state| {
        std::mem::replace(&mut state.stepped_aside, aside) != aside
    });
    if changed {
        let insert_after = if aside { HWND_BOTTOM } else { HWND_TOPMOST };
        // SAFETY: a valid window owned by this thread; only the z-order changes,
        // so the position and size passed are ignored.
        unsafe {
            let _ = SetWindowPos(
                raw,
                Some(insert_after),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
    aside
}

/// Whether the window in front is one its app marked fullscreen, on the
/// screen `window` is on.
fn marked_in_front_on_screen_of(window: HWND) -> bool {
    // SAFETY: plain queries of the window in front and the screens two
    // windows are on.
    unsafe {
        let foreground = GetForegroundWindow();
        let marked = MARKED.with(|marked| marked.borrow().contains(&(foreground.0 as isize)));
        let same_screen = MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST) == MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        counts_as_fullscreen(process_of(foreground), GetCurrentProcessId(), marked && same_screen)
    }
}

/// Whether the window in front covers the whole screen `window` is on.
fn foreground_covers_screen_of(window: HWND) -> bool {
    // SAFETY: plain queries; the shell and the desktop never count as in front.
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.0.is_null() || foreground == GetShellWindow() || foreground == GetDesktopWindow()
        {
            return false;
        }
        let mut frame = RECT::default();
        if GetWindowRect(foreground, &mut frame).is_err() {
            return false;
        }
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        let mut information = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut information).as_bool() {
            return false;
        }
        let fills = covers(rectangle(frame), rectangle(information.rcMonitor));
        counts_as_fullscreen(process_of(foreground), GetCurrentProcessId(), fills)
    }
}

fn rectangle(rect: RECT) -> ScreenRectangle {
    ScreenRectangle {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

/// Whether the foreground window covers the whole screen it is on: what the
/// Windows key hook stands aside for (WK-7). Plain queries only; the hook
/// calls this on Windows key and chord presses. With a screen tool's overlay
/// in front the hook keeps taking the key, as over any window of Hexway's.
pub fn foreground_covers_any_screen() -> bool {
    // SAFETY: plain queries; the shell and the desktop never count as in front.
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.0.is_null() || foreground == GetShellWindow() || foreground == GetDesktopWindow() {
            return false;
        }
        let mut frame = RECT::default();
        if GetWindowRect(foreground, &mut frame).is_err() {
            return false;
        }
        let monitor = MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST);
        let mut information = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut information).as_bool() {
            return false;
        }
        let fills = covers(rectangle(frame), rectangle(information.rcMonitor));
        counts_as_fullscreen(process_of(foreground), GetCurrentProcessId(), fills)
    }
}

/// Whether a window in front that fills or was marked for a screen
/// (`fills_screen`) counts as fullscreen there: never when it belongs to this
/// process. A process that cannot be read counts as another's.
pub(super) fn counts_as_fullscreen(foreground_process: Option<u32>, own_process: u32, fills_screen: bool) -> bool {
    fills_screen && foreground_process != Some(own_process)
}

/// Whether `frame` covers all of `screen`.
pub(super) fn covers(frame: ScreenRectangle, screen: ScreenRectangle) -> bool {
    frame.left <= screen.left
        && frame.top <= screen.top
        && frame.right >= screen.right
        && frame.bottom >= screen.bottom
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{counts_as_fullscreen, covers};
    use crate::platform::ScreenRectangle;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn only_a_window_covering_the_whole_screen_counts() {
        let screen = rect(1920, 0, 3840, 1080);
        assert!(covers(rect(1920, 0, 3840, 1080), screen));
        assert!(covers(rect(1912, -8, 3848, 1088), screen), "a frame past the edges");
        assert!(!covers(rect(1920, 0, 3840, 1040), screen), "a maximized window");
        assert!(!covers(rect(0, 0, 1920, 1080), screen), "the other screen");
        assert!(!covers(rect(1920, 40, 3840, 1080), screen), "short of the top");
        assert!(!covers(rect(1960, 0, 3840, 1080), screen), "short of the left");
    }

    #[test]
    fn a_window_of_this_process_never_counts_as_fullscreen() {
        let own = 4120;
        assert!(counts_as_fullscreen(Some(7316), own, true), "another app filling the screen");
        assert!(!counts_as_fullscreen(Some(own), own, true), "a screen tool's overlay");
        assert!(counts_as_fullscreen(None, own, true), "an owner that cannot be read");
        assert!(!counts_as_fullscreen(Some(7316), own, false), "another app short of the screen");
        assert!(!counts_as_fullscreen(Some(own), own, false));
    }
}
