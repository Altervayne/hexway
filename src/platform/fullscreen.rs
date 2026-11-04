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
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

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

/// Whether an app in exclusive fullscreen is in front, as of the last
/// refresh on the UI thread. The Windows key hook reads it with a plain load.
static EXCLUSIVE_FRONT: AtomicBool = AtomicBool::new(false);
/// The window in front when `EXCLUSIVE_FRONT` was taken, by its bits: the
/// answer holds only while that window stays in front.
static EXCLUSIVE_WINDOW: AtomicIsize = AtomicIsize::new(0);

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
    refresh_exclusive_front();
}

/// Read the shell's exclusive-fullscreen state again. UI thread only: the
/// query is slow enough to get a keyboard hook removed.
pub fn refresh_exclusive_front() {
    // SAFETY: a plain query of the window in front.
    let foreground = unsafe { GetForegroundWindow() }.0 as isize;
    EXCLUSIVE_WINDOW.store(foreground, Ordering::Relaxed);
    EXCLUSIVE_FRONT.store(exclusive_fullscreen_front(), Ordering::Relaxed);
}

/// The last refreshed answer of `exclusive_fullscreen_front`, true only while
/// the window it was taken for is still in front. A cheap window query, never
/// a shell call, so the hook can use it.
pub fn exclusive_fullscreen_front_cached() -> bool {
    // SAFETY: a plain query of the window in front.
    let foreground = unsafe { GetForegroundWindow() }.0 as isize;
    exclusive_holds(EXCLUSIVE_FRONT.load(Ordering::Relaxed), EXCLUSIVE_WINDOW.load(Ordering::Relaxed), foreground)
}

/// Whether a cached exclusive answer still holds: it said exclusive, for the
/// window that is still in front.
fn exclusive_holds(exclusive: bool, answered_for: isize, foreground: isize) -> bool {
    exclusive && answered_for == foreground
}

/// Put `window` aside while a fullscreen window covers its screen, and back
/// in the topmost band otherwise. A Hexway surface about to take the
/// foreground (`hexway_front`) keeps it in the band. Returns whether it is
/// aside. The z-order changes only when that changed.
pub fn follow_fullscreen(window: WindowHandle, hexway_front: bool) -> bool {
    let raw = window.hwnd();
    let open = FULLSCREEN_OPEN.with(Cell::get);
    let aside = steps_aside(open, open && foreground_covers_screen_of(raw), marked_in_front_on_screen_of(raw), hexway_front);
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

/// Whether a bar steps aside: the shell reported a fullscreen window (`open`)
/// that covers the bar's screen, or the window in front was marked fullscreen
/// there. Never while a Hexway surface is about to be in front.
fn steps_aside(open: bool, covers: bool, marked_here: bool, hexway_front: bool) -> bool {
    !hexway_front && ((open && covers) || marked_here)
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

/// Whether another process's app runs in exclusive fullscreen and is in
/// front: what the Windows key hook leaves to Windows. It asks the shell, so it
/// runs on the UI thread only and the hook reads the cached answer. A borderless fullscreen
/// window is not exclusive, and a window of this process never counts, so the
/// hook keeps taking the key over a screen tool's overlay.
pub fn exclusive_fullscreen_front() -> bool {
    // SAFETY: plain queries of the window in front and this process's id.
    let (foreground, own_process) = unsafe { (GetForegroundWindow(), GetCurrentProcessId()) };
    counts_as_fullscreen(process_of(foreground), own_process, super::presentation::exclusive_fullscreen_now())
}

fn rectangle(rect: RECT) -> ScreenRectangle {
    ScreenRectangle {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

/// Whether the foreground window covers the whole screen it is on. A window
/// of this process never counts, so a screen tool's overlay is no fullscreen
/// app. Plain queries only.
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
    use super::{counts_as_fullscreen, covers, exclusive_holds, steps_aside};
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
    fn a_cached_exclusive_answer_holds_only_for_the_window_it_was_taken_for() {
        assert!(exclusive_holds(true, 0x4A0, 0x4A0), "the game is still in front");
        assert!(!exclusive_holds(true, 0x4A0, 0x5B2), "alt-tabbed to another window");
        assert!(!exclusive_holds(false, 0x4A0, 0x4A0), "the answer was not exclusive");
        assert!(!exclusive_holds(false, 0x4A0, 0x5B2));
    }

    #[test]
    fn a_bar_steps_aside_for_a_covering_or_marked_window_but_never_for_hexway_in_front() {
        assert!(steps_aside(true, true, false, false), "a fullscreen window covers the screen");
        assert!(steps_aside(false, false, true, false), "a marked window in front");
        assert!(!steps_aside(true, false, false, false), "the window does not cover this screen");
        assert!(!steps_aside(false, true, false, false), "the shell reported none");
        assert!(!steps_aside(true, true, true, true), "a Hexway surface is in front");
        assert!(!steps_aside(false, false, false, false));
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
