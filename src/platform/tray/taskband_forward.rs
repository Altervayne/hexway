//! Passing an app's overlay and progress calls on to Explorer, so its hidden
//! taskbar keeps every button's badges and is whole the moment the role is
//! given back. Each goes to the window Explorer's own tray names in its
//! `TaskbandHWND` property, read fresh for every send and checked to belong
//! to Explorer's process, under the same bounded wait as a tray notice. An
//! overlay goes as the tray's own copy of the icon, held until the send
//! returns; the app's handle is never passed on. A call that cannot land is
//! remembered by its window, so the window is asked to send its badges
//! again once the role is given back.

// -- Std Imports --
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{GetPropW, SMTO_ABORTIFHUNG, SMTO_BLOCK, SendMessageTimeoutW};

// -- Crate Imports --
use super::forwarder::Outgoing;
use super::shell_trays::ExplorerTray;
use super::taskband::TASKBAND_PROPERTY;
use super::tray_facts::TrayIconCopy;
use crate::platform::foreign::window_process;
use crate::tray::{NOTICE_TIMEOUT, OVERLAY_MESSAGE};

/// The most windows remembered for a call that did not land.
const MOST_MISSED: usize = 256;

/// One overlay or progress call on its way to Explorer.
pub(super) struct TaskbandOutgoing {
    pub(super) message: u32,
    /// The app's window bits.
    pub(super) window: isize,
    /// The progress state or value; unused for an overlay.
    pub(super) lparam: isize,
    /// The tray's copy of the overlay icon; `None` clears it.
    pub(super) icon: Option<Arc<TrayIconCopy>>,
}

/// The windows whose calls did not reach Explorer.
#[derive(Default)]
pub(super) struct BadgeMisses {
    incomplete: AtomicBool,
    windows: Mutex<Vec<isize>>,
}

impl BadgeMisses {
    /// A call for `window` did not land.
    pub(super) fn note(&self, window: isize) {
        self.incomplete.store(true, Ordering::Relaxed);
        if let Ok(mut windows) = self.windows.lock() {
            if !windows.contains(&window) && windows.len() < MOST_MISSED {
                windows.push(window);
            }
        }
    }

    /// The lane gave up `lost` undelivered: a call's window is remembered.
    pub(super) fn note_lost(&self, lost: impl IntoIterator<Item = Outgoing>) {
        for outgoing in lost {
            if let Outgoing::Taskband(call) = outgoing {
                self.note(call.window);
            }
        }
    }

    /// Whether any call did not land.
    pub(super) fn incomplete(&self) -> bool {
        self.incomplete.load(Ordering::Relaxed)
    }

    /// The windows remembered, leaving none.
    pub(super) fn take(&self) -> Vec<isize> {
        self.windows.lock().map(|mut windows| std::mem::take(&mut *windows)).unwrap_or_default()
    }
}

/// Send `outgoing` to the window Explorer's tray names. Returns whether it
/// landed.
pub(super) fn send_taskband(explorer: &mut ExplorerTray, outgoing: &TaskbandOutgoing) -> bool {
    let Some(target) = explorer.find().and_then(explorer_taskband) else {
        return false;
    };
    let lparam = if outgoing.message == OVERLAY_MESSAGE {
        outgoing.icon.as_ref().map_or(0, |icon| icon.bits())
    } else {
        outgoing.lparam
    };
    // SAFETY: plain values to a window of Explorer's; the icon copy stays
    // alive in `outgoing` until the call returns. The wait is bounded and
    // gives up at once on a window that stopped answering.
    let sent = unsafe {
        SendMessageTimeoutW(
            HWND(target as *mut core::ffi::c_void),
            outgoing.message,
            WPARAM(outgoing.window as usize),
            LPARAM(lparam),
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            NOTICE_TIMEOUT,
            None,
        )
    };
    sent.0 != 0
}

/// The window Explorer's tray `tray` names for the taskbar list's calls,
/// when it is a window of the same process.
pub(in crate::platform) fn explorer_taskband(tray: isize) -> Option<isize> {
    // SAFETY: reads a property of a window of another process; a handle that
    // names no window reads as none.
    let named = unsafe { GetPropW(HWND(tray as *mut core::ffi::c_void), TASKBAND_PROPERTY) };
    let target = named.0 as isize;
    let explorer = window_process(tray)?;
    (target != 0 && window_process(target) == Some(explorer)).then_some(target)
}
