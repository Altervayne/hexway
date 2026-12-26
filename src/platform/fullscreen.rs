//! Stepping aside for a fullscreen window, screen by screen. Each bar reads
//! the z-order of its own screen (see `fullscreen_front`): while a window
//! there covers the screen, or its app marked it fullscreen through the
//! taskbar list, and nothing that counts stands above it, the bar steps aside
//! to the bottom of the z-order. The focus does not decide, so work on
//! another screen leaves a fullscreen app's bar aside. The shell's report of
//! a fullscreen window only asks for a new decision. A Hexway surface in
//! front on the bar's screen, or about to be, keeps that bar in the band. A
//! window of this process never counts: a screen tool's overlay covers its
//! screen and takes the foreground, and is no fullscreen app.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::thread::LocalKey;

// -- Windows Imports --
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    GetDesktopWindow, GetForegroundWindow, GetShellWindow, GetWindowRect, HWND_BOTTOM,
    HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
};

// -- Crate Imports --
use super::bar_band_reading::has_topmost_style;
use super::foreign::{is_hexway_window, process_of};
use super::fullscreen_front::{front_may_be_exclusive, read_screen_front};
use super::most_recent_error_code;
use super::monitor::ScreenRectangle;
use super::window::WindowHandle;
use super::window_state::window_state_mut;

thread_local! {
    /// The windows their apps marked fullscreen, by their bits.
    static MARKED: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
    /// A bar's move aside failed, and that was said.
    static STEP_ASIDE_FAILED_SAID: Cell<bool> = const { Cell::new(false) };
    /// A bar's move back into the band failed, and that was said.
    static REJOIN_FAILED_SAID: Cell<bool> = const { Cell::new(false) };
    /// A bar kept `WS_EX_TOPMOST` at the bottom of the z-order, and that was
    /// said.
    static TOPMOST_KEPT_SAID: Cell<bool> = const { Cell::new(false) };
    /// A bar aside was found top-most again, and that was said.
    static RAISED_ASIDE_SAID: Cell<bool> = const { Cell::new(false) };
}

/// The windows their apps marked fullscreen are `windows`, by their bits.
pub fn set_marked_fullscreen(windows: Vec<isize>) {
    MARKED.with(|marked| *marked.borrow_mut() = windows);
}

/// Put `window` aside while a fullscreen app is in front on its screen, and
/// back in the topmost band otherwise. A Hexway surface about to take the
/// foreground over this bar (`hexway_front`) keeps it in the band. Returns
/// whether it is aside. The z-order changes only when that changed, or when
/// a bar aside was found top-most again; a move that fails leaves the bar
/// where it was, said once per run for each direction.
pub fn follow_fullscreen(window: WindowHandle, hexway_front: bool) -> bool {
    let raw = window.hwnd();
    // SAFETY: the nearest-monitor flag always yields a monitor.
    let monitor = unsafe { MonitorFromWindow(raw, MONITOR_DEFAULTTONEAREST) };
    let held = MARKED.with(|marked| read_screen_front(monitor, &marked.borrow())).is_held();
    let aside = steps_aside(held, hexway_front || hexway_in_front_on(monitor));
    let Some(cached) = window_state_mut(raw).map(|state| state.stepped_aside) else {
        return aside;
    };
    let raised = cached && aside && has_topmost_style(raw);
    if cached == aside && !raised {
        return aside;
    }
    if raised {
        say_once(&RAISED_ASIDE_SAID, || {
            "hexway: a bar aside for a fullscreen window stood in the top-most band again and goes back down".to_owned()
        });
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

/// Whether one of Hexway's own windows is in front on the screen `monitor`.
fn hexway_in_front_on(monitor: HMONITOR) -> bool {
    // SAFETY: plain queries of the window in front and the screen it is on.
    unsafe {
        let foreground = GetForegroundWindow();
        !foreground.0.is_null()
            && is_hexway_window(foreground.0 as isize)
            && MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST) == monitor
    }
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

/// Whether a bar steps aside: a fullscreen app holds its screen (`held`),
/// and no Hexway surface is in front there, or about to be (`hexway_here`).
pub(super) fn steps_aside(held: bool, hexway_here: bool) -> bool {
    held && !hexway_here
}

/// Whether another process's app runs in exclusive fullscreen and is in
/// front: Start opened over it stays open through the display change the app
/// makes as it loses the focus. It asks the shell and waits a short bounded
/// time, so it runs on the UI thread only, never in the Windows key hook. A
/// borderless fullscreen window is not exclusive, unless no answer came and
/// the two cannot be told apart. A window of this process never counts.
pub fn exclusive_fullscreen_front() -> bool {
    // SAFETY: plain queries of the window in front and this process's id.
    let (foreground, own_process) = unsafe { (GetForegroundWindow(), GetCurrentProcessId()) };
    counts_as_fullscreen(process_of(foreground), own_process, super::presentation::exclusive_fullscreen_now())
}

/// Whether another process's app in front is fullscreen, borderless or
/// exclusive, or marked itself so: by its place and its frame alone, as the
/// bars judge it, so a maximized window is none. Plain queries only.
pub fn fullscreen_app_front() -> bool {
    // SAFETY: a plain query of the window in front.
    let front = unsafe { GetForegroundWindow() }.0 as isize;
    MARKED.with(|marked| marked.borrow().contains(&front)) || front_may_be_exclusive()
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
    fn a_bar_steps_aside_for_a_held_screen_unless_hexway_is_in_front_there() {
        assert!(steps_aside(true, false), "a fullscreen app holds the screen");
        assert!(!steps_aside(true, true), "Start or a flyout in front on this screen");
        assert!(!steps_aside(false, false), "the screen is open");
        assert!(!steps_aside(false, true));
    }

    #[test]
    fn hexway_in_front_on_another_screen_leaves_the_held_screen_s_bar_aside() {
        // Start open on screen B over a game on screen A: each bar weighs
        // Hexway only on its own screen.
        let (held_a, hexway_on_a) = (true, false);
        let (held_b, hexway_on_b) = (false, true);
        assert!(steps_aside(held_a, hexway_on_a), "bar A");
        assert!(!steps_aside(held_b, hexway_on_b), "bar B");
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
