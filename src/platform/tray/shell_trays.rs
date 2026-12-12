//! The shell's tray windows as the tray role sees them: which one apps find
//! first, Explorer's own (the first `Shell_TrayWnd` in z-order that an
//! `explorer.exe` process owns, never one of Hexway's), raising Hexway's
//! above it, and telling every app to add its icons again.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, HWND_BROADCAST, HWND_TOPMOST, IsWindow, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SendNotifyMessageW, SetWindowPos,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use crate::platform::foreign::{process_facts, window_process};
use crate::platform::taskbar_created::{note_own_taskbar_created, taskbar_created_message};
use crate::tray::TrayLook;

/// The class every tray window has.
pub(super) const TRAY_CLASS: PCWSTR = w!("Shell_TrayWnd");

/// Explorer's own tray window, remembered once found, so a look costs no
/// process query while it lives.
#[derive(Default)]
pub(in crate::platform) struct ExplorerTray {
    known: Option<isize>,
}

impl ExplorerTray {
    /// Explorer's tray window by its handle bits, found again when the one
    /// known is gone.
    pub(in crate::platform) fn find(&mut self) -> Option<isize> {
        if let Some(bits) = self.known {
            // SAFETY: asks whether a handle names a window; any value is safe.
            if unsafe { IsWindow(Some(HWND(bits as *mut core::ffi::c_void))) }.as_bool() {
                return Some(bits);
            }
        }
        self.known = first_explorer_tray();
        self.known
    }
}

/// The first `Shell_TrayWnd` in z-order an `explorer.exe` process owns.
fn first_explorer_tray() -> Option<isize> {
    // SAFETY: reads this process's id.
    let own = unsafe { GetCurrentProcessId() };
    let mut after: Option<HWND> = None;
    loop {
        // SAFETY: a static class name; top-level windows only, in z-order.
        let found = unsafe { FindWindowExW(None, after, TRAY_CLASS, PCWSTR::null()) }.ok()?;
        after = Some(found);
        let bits = found.0 as isize;
        let Some(process) = window_process(bits).filter(|process| *process != own) else {
            continue;
        };
        if is_explorer_process(process) {
            return Some(bits);
        }
    }
}

/// Whether the process `process` runs `explorer.exe`.
pub(in crate::platform) fn is_explorer_process(process: u32) -> bool {
    process_facts(process).image_path.to_ascii_lowercase().ends_with("\\explorer.exe")
}

/// What the tray role sees now, Hexway's tray window being `ours`.
pub(super) fn look(ours: HWND, explorer: &mut ExplorerTray) -> TrayLook {
    // SAFETY: a static class name; finds the tray window apps find.
    let first = unsafe { FindWindowW(TRAY_CLASS, PCWSTR::null()) }.ok();
    TrayLook { ours_first: first == Some(ours), explorer: explorer.find() }
}

/// Put `ours` first among the topmost windows, without activating it.
pub(super) fn raise(ours: HWND) {
    // SAFETY: a window this thread owns; no move, no size, no activation.
    unsafe {
        let _ = SetWindowPos(ours, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// Tell every app to add its icons again, to whichever tray it finds first.
/// The host hears it too and knows it for Hexway's own.
pub(in crate::platform) fn broadcast_taskbar_created() {
    let message = taskbar_created_message();
    if message == 0 {
        return;
    }
    note_own_taskbar_created();
    // SAFETY: posts to every top-level window without waiting on any.
    unsafe {
        let _ = SendNotifyMessageW(HWND_BROADCAST, message, WPARAM(0), LPARAM(0));
    }
}
