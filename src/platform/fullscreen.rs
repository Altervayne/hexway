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
use std::thread::LocalKey;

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
use super::bar_band_reading::has_topmost_style;
use super::foreign::process_of;
use super::most_recent_error_code;
use super::monitor::ScreenRectangle;
use super::window::WindowHandle;
use super::window_state::window_state_mut;

thread_local! {
    /// Set from the shell's report that a fullscreen window opened until it
    /// reports that the window closed.
    static FULLSCREEN_OPEN: Cell<bool> = const { Cell::new(false) };
    /// The windows their apps marked fullscreen, by their bits.
    static MARKED: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
    /// A bar's move aside failed, and that was said.
    static STEP_ASIDE_FAILED_SAID: Cell<bool> = const { Cell::new(false) };
    /// A bar's move back into the band failed, and that was said.
    static REJOIN_FAILED_SAID: Cell<bool> = const { Cell::new(false) };
    /// A bar kept `WS_EX_TOPMOST` at the bottom of the z-order, and that was
    /// said.
    static TOPMOST_KEPT_SAID: Cell<bool> = const { Cell::new(false) };
}

/// The windows their apps marked fullscreen are `windows`, by their bits.
pub fn set_marked_fullscreen(windows: Vec<isize>) {
    MARKED.with(|marked| *marked.borrow_mut() = windows);
}

/// The shell reported a fullscreen window opening (`open`) or closing.
pub(super) fn note_fullscreen(open: bool) {
    FULLSCREEN_OPEN.with(|fullscreen_open| fullscreen_open.set(open));
}

/// Put `window` aside while a fullscreen window covers its screen, and back
/// in the topmost band otherwise. A Hexway surface about to take the
/// foreground (`hexway_front`) keeps it in the band. Returns whether it is
/// aside. The z-order changes only when that changed, and a move that fails
/// leaves the bar where it was, said once per run for each direction.
pub fn follow_fullscreen(window: WindowHandle, hexway_front: bool) -> bool {
    let raw = window.hwnd();
    let open = FULLSCREEN_OPEN.with(Cell::get);
    let aside = steps_aside(open, open && foreground_covers_screen_of(raw), marked_in_front_on_screen_of(raw), hexway_front);
    let Some(cached) = window_state_mut(raw).map(|state| state.stepped_aside) else {
        return aside;
    };
    if cached == aside {
        return aside;
    }
    let insert_after = if aside { HWND_BOTTOM } else { HWND_TOPMOST };
    // SAFETY: a valid window owned by this thread; only the z-order changes,
    // so the position and size passed are ignored.
    let moved = unsafe { SetWindowPos(raw, Some(insert_after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    let moved = moved.map_err(|_| most_recent_error_code());
    let now = next_aside(cached, aside, moved.is_ok());
    if let Some(state) = window_state_mut(raw) {
        state.stepped_aside = now;
    }
    match moved {
        Err(code) => {
            let said = if aside { &STEP_ASIDE_FAILED_SAID } else { &REJOIN_FAILED_SAID };
            say_once(said, || move_failed_line(aside, code));
        }
        Ok(()) if aside && has_topmost_style(raw) => say_once(&TOPMOST_KEPT_SAID, || {
            "hexway: a bar kept its top-most style after stepping aside for a fullscreen window".to_owned()
        }),
        Ok(()) => {}
    }
    now
}

/// Whether a bar counts as stepped aside after a change from `cached` to
/// `wanted`: a move that failed keeps the old state, so the next change
/// tries again.
fn next_aside(cached: bool, wanted: bool, moved: bool) -> bool {
    if moved { wanted } else { cached }
}

/// The line for a bar whose move aside (`aside`) or back failed with `code`.
fn move_failed_line(aside: bool, code: u32) -> String {
    let move_name = if aside { "step aside for a fullscreen window" } else { "rejoin the top-most band" };
    format!("hexway: a bar could not {move_name} (error 0x{code:08X}); the next change tries again")
}

/// Say the line `line` makes, once per run for the flag `said`.
fn say_once(said: &'static LocalKey<Cell<bool>>, line: impl FnOnce() -> String) {
    if !said.with(|said| said.replace(true)) {
        eprintln!("{}", line());
    }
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
/// front: Start opened over it stays open through the display change the app
/// makes as it loses the focus. It asks the shell, so it runs on the UI
/// thread only, never in the Windows key hook. A borderless fullscreen window
/// is not exclusive, and a window of this process never counts.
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
    use super::{counts_as_fullscreen, covers, move_failed_line, next_aside, steps_aside};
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

    #[test]
    fn a_failed_move_keeps_the_old_state_so_the_next_change_tries_again() {
        assert!(next_aside(false, true, true), "stepped aside");
        assert!(!next_aside(true, false, true), "rejoined the band");
        assert!(!next_aside(false, true, false), "the step aside failed");
        assert!(next_aside(true, false, false), "the rejoin failed");
    }

    #[test]
    fn a_failed_move_is_said_with_its_direction_and_code() {
        assert_eq!(
            move_failed_line(false, 5),
            "hexway: a bar could not rejoin the top-most band (error 0x00000005); the next change tries again"
        );
        assert!(move_failed_line(true, 1400).starts_with("hexway: a bar could not step aside for a fullscreen window (error 0x00000578)"));
    }
}
