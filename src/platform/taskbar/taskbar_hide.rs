//! Hiding the Windows taskbar and putting it back. Its windows, on every
//! screen, are hidden and shown again without waiting on Explorer
//! (`ShowWindowAsync`), so a hung Explorer never hangs the caller. The
//! auto-hide setting that goes with it is read and set in
//! `taskbar_state.rs`.

// -- Std Imports --
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{IsWindowVisible, SW_HIDE, SW_SHOWNA, ShowWindowAsync};

// -- Crate Imports --
use super::show_notes::{WindowLook, note_found_unheard, note_looked, settle_finds};
use super::taskbar_exemption::exempt;
use super::windows_taskbar::windows_taskbar_windows;
use crate::platform::foreign::{class_of, screen_of};
use crate::platform::sent_rest::rest_answering_sent;
use crate::platform::tray::{note_unheard_show, trace_start};

/// The longest a take waits for the main taskbar window to read hidden, and
/// how often it looks meanwhile.
const HIDDEN_BOUND: Duration = Duration::from_secs(1);
const HIDDEN_POLL: Duration = Duration::from_millis(50);

/// Hexway hid the Windows taskbar and has not shown it again.
static HEXWAY_HIDES: AtomicBool = AtomicBool::new(false);

pub(in crate::platform) fn hexway_hides_taskbars() -> bool {
    HEXWAY_HIDES.load(Ordering::Relaxed)
}

/// Hide every window of the Windows taskbar. Returns whether there was one
/// to hide.
pub fn hide_windows_taskbars() -> bool {
    let windows = windows_taskbar_windows();
    HEXWAY_HIDES.store(true, Ordering::Relaxed);
    for (window, _) in &windows {
        // SAFETY: asks another process's window to hide, without waiting.
        unsafe {
            let _ = ShowWindowAsync(*window, SW_HIDE);
        }
    }
    !windows.is_empty()
}

/// Whether a look hides a taskbar window of the process `owner` that shows,
/// the held Explorer being `process`: only that Explorer's, and never the
/// one shown on purpose (`exempt`).
fn hidden_by_level(owner: u32, process: u32, exempt: bool) -> bool {
    owner == process && !exempt
}

/// Hide the windows of the Windows taskbar owned by the Explorer process
/// `process` that show again; another process's, such as a restarted
/// Explorer's before its auto-hide is set back, are left alone, and so is a
/// window shown on purpose. Returns how many there were. Each one shown with
/// no show event heard and no hide in flight waits for its event
/// (`settle_unheard_shows`), with `by` naming the look that found it.
pub fn hide_shown_taskbars(process: u32, by: &'static str) -> usize {
    let mut hidden = 0;
    let windows = windows_taskbar_windows().into_iter();
    for (window, _) in windows.filter(|(window, owner)| hidden_by_level(*owner, process, exempt(window.0 as isize))) {
        // SAFETY: asks whether a window the system just named is visible.
        let visible = unsafe { IsWindowVisible(window) }.as_bool();
        let WindowLook::Shown { unheard } = note_looked(window.0 as isize, visible) else {
            continue;
        };
        // SAFETY: asks another process's window to hide, without waiting.
        unsafe {
            let _ = ShowWindowAsync(window, SW_HIDE);
        }
        hidden += 1;
        if unheard {
            note_found_unheard(window.0 as isize, by);
        }
    }
    hidden
}

/// A tick at `now`: the windows a look hid whose show event had its time and
/// never came are traced and counted for the hold. Returns how many.
pub fn settle_unheard_shows(now: Duration) -> u32 {
    let mut unheard = 0;
    for (window, by) in settle_finds(now) {
        note_unheard_show(by);
        unheard += 1;
        trace_start("taskbar window hidden with no show heard", || {
            let window = HWND(window as *mut core::ffi::c_void);
            unheard_detail(&class_of(window), screen_of(window).as_deref(), by)
        });
    }
    unheard
}

/// The detail of the line for a taskbar window of the class `class` on the
/// screen `screen`, found shown by the look `by` with no show event heard.
fn unheard_detail(class: &str, screen: Option<&str>, by: &str) -> String {
    let which = if class.eq_ignore_ascii_case("Shell_TrayWnd") { "primary" } else { "secondary" };
    let screen = screen.unwrap_or("unknown");
    format!("({which} {class} on {screen}, look: {by})")
}

/// Show every window of the Windows taskbar again, never activating one.
pub fn show_windows_taskbars() {
    HEXWAY_HIDES.store(false, Ordering::Relaxed);
    for (window, _) in windows_taskbar_windows() {
        // SAFETY: asks another process's window to show, without waiting.
        unsafe {
            let _ = ShowWindowAsync(window, SW_SHOWNA);
        }
    }
}

/// Whether Explorer's main taskbar exists and is hidden.
pub fn windows_taskbar_hidden() -> bool {
    windows_taskbar_windows()
        .into_iter()
        .next()
        // SAFETY: asks whether a window the system just named is visible.
        .is_some_and(|(window, _)| !unsafe { IsWindowVisible(window) }.as_bool())
}

/// Wait, at most `HIDDEN_BOUND`, for Explorer's main taskbar window to read
/// hidden after a hide was asked without waiting. Returns whether it does.
/// The rest answers what is sent to this thread meanwhile, as Explorer lays
/// out its appbars and waits on the bars.
pub fn await_taskbar_hidden() -> bool {
    let began = Instant::now();
    loop {
        if windows_taskbar_hidden() {
            return true;
        }
        let waited = began.elapsed();
        if waited >= HIDDEN_BOUND {
            return false;
        }
        rest_answering_sent(HIDDEN_POLL.min(HIDDEN_BOUND - waited));
    }
}

/// The `explorer.exe` process that owns the Windows taskbar, for watching
/// its windows show.
pub fn windows_taskbar_process() -> Option<u32> {
    windows_taskbar_windows().into_iter().map(|(_, process)| process).next()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{hidden_by_level, unheard_detail};

    #[test]
    fn a_look_hides_only_the_held_explorer_s_windows_and_never_the_one_shown_on_purpose() {
        assert!(hidden_by_level(40, 40, false));
        assert!(!hidden_by_level(40, 40, true), "shown on purpose: not hidden, not counted");
        assert!(!hidden_by_level(41, 40, false), "a restarted Explorer's");
    }

    #[test]
    fn an_unheard_taskbar_window_is_named_by_its_taskbar_its_screen_and_the_look() {
        assert_eq!(
            unheard_detail("Shell_SecondaryTrayWnd", Some("\\\\.\\DISPLAY2"), "bands"),
            "(secondary Shell_SecondaryTrayWnd on \\\\.\\DISPLAY2, look: bands)"
        );
        assert_eq!(unheard_detail("Shell_TrayWnd", None, "tick"), "(primary Shell_TrayWnd on unknown, look: tick)");
    }
}
