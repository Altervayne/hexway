//! The asks the tray thread makes so windows send their badges again: to the
//! windows just shown, and, once the role is given back, to the windows that
//! added thumbnail buttons or asked the taskbar about themselves and to those
//! whose calls did not reach Explorer.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::SendNotifyMessageW;

// -- Crate Imports --
use super::forwarder::Outgoing;
use super::shell_trace::trace_badge;
use super::trace_lines::button_created_line;
use super::trace_sources::processes_of_windows;
use super::tray_thread::TrayThread;
use crate::platform::taskbar_created::taskbar_button_created_message;
use crate::tray::PaceStep;

/// Ask the windows the UI named, each just shown, to send their badges again
/// as Explorer's own taskbar would on creating their buttons; asked once a
/// show, and only while the badges reach the tray window. Nothing changes in
/// the book, so there is nothing to hand over.
pub(super) fn ask_shown_windows(state: &mut TrayThread) -> PaceStep {
    let windows = state.shared.asks.lock().map(|mut asks| std::mem::take(&mut *asks)).unwrap_or_default();
    if state.badges.on && state.role.holds() {
        post_button_created(&windows, "show");
    }
    PaceStep::Idle
}

/// Once the windows are gone: ask the windows that added thumbnail buttons
/// or asked the taskbar about themselves, and those whose calls did not
/// reach Explorer, to send them again, now to Explorer's taskbar. `dropped`
/// is what the lane gave up undelivered.
pub(super) fn give_back_badges(state: &mut TrayThread, dropped: Vec<Outgoing>) {
    state.lane.badge_misses.note_lost(dropped);
    let mut windows = std::mem::take(&mut state.badges.thumb_bar);
    for window in state.badges.thumbs.windows().into_iter().chain(state.badges.marks.windows()) {
        if !windows.contains(&window) {
            windows.push(window);
        }
    }
    state.badges.thumbs.clear();
    state.badges.marks.clear();
    if state.lane.badge_misses.incomplete() {
        for window in state.lane.badge_misses.take() {
            if !windows.contains(&window) {
                windows.push(window);
            }
        }
    }
    post_button_created(&windows, "give back");
}

/// Post `TaskbarButtonCreated` to each of `windows`, waiting on none; `why`
/// ("take", "show" or "give back") is only for the trace.
pub(super) fn post_button_created(windows: &[isize], why: &str) {
    let message = taskbar_button_created_message();
    // The take says so when it asks nobody, so a missing line is never "did
    // not run"; the other asks come often and say nothing then.
    if message == 0 || (windows.is_empty() && why != "take") {
        return;
    }
    trace_badge(|| button_created_line(windows.len(), why, &processes_of_windows(windows)));
    for bits in windows {
        // SAFETY: posts to another thread's window without waiting; a handle
        // that names no window fails the call.
        unsafe {
            let _ = SendNotifyMessageW(HWND(*bits as *mut core::ffi::c_void), message, WPARAM(0), LPARAM(0));
        }
    }
}
