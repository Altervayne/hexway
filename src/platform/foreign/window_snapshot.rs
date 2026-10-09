//! What the desktop looks like at one moment, as a hive switch records it to
//! put back later: every tracked window in z-order, top first, with its
//! state, its visible frame, the screen holding most of it, and its own
//! placement record, kept opaque so it goes back exactly as the window
//! manager gave it. Every read here leaves the window's thread alone, so the
//! UI thread takes a snapshot while a window hangs.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowPlacement, IsHungAppWindow, IsIconic,
    IsZoomed, WINDOWPLACEMENT, WINDOWPLACEMENT_FLAGS, WS_EX_TOPMOST,
};
use windows::core::BOOL;

// -- Crate Imports --
use super::foreign_window::ForeignWindow;
use super::frame_bounds::visible_rect;
use super::taskbar_rule::{is_tracked, read_traits};
use super::window_enumeration::screen_of;
use crate::platform::monitor::{ScreenRectangle, enumerate_monitors};

/// A window's own placement record, as the window manager gave it: shown
/// state, restored rectangle, and the corners it minimizes and maximizes
/// to. Opaque above `platform`; `Send`, so it travels to the arranger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedPlacement {
    flags: u32,
    show_command: u32,
    minimized_at: (i32, i32),
    maximized_at: (i32, i32),
    restored: ScreenRectangle,
    /// The primary work area's corner when it was read: the restored
    /// rectangle is relative to it.
    origin: (i32, i32),
}

impl SavedPlacement {
    pub(in crate::platform) fn from_record(
        record: &WINDOWPLACEMENT,
        origin: (i32, i32),
    ) -> SavedPlacement {
        let rect = record.rcNormalPosition;
        SavedPlacement {
            origin,
            flags: record.flags.0,
            show_command: record.showCmd,
            minimized_at: (record.ptMinPosition.x, record.ptMinPosition.y),
            maximized_at: (record.ptMaxPosition.x, record.ptMaxPosition.y),
            restored: ScreenRectangle {
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.bottom,
            },
        }
    }

    /// The record to hand back to the window manager, shown with
    /// `show_command`, its rectangle moved by however far the primary work
    /// area's corner moved since, to `origin`.
    pub(in crate::platform) fn record(
        &self,
        show_command: u32,
        origin: (i32, i32),
    ) -> WINDOWPLACEMENT {
        let (across, down) = (self.origin.0 - origin.0, self.origin.1 - origin.1);
        WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            flags: WINDOWPLACEMENT_FLAGS(self.flags),
            showCmd: show_command,
            ptMinPosition: POINT {
                x: self.minimized_at.0,
                y: self.minimized_at.1,
            },
            ptMaxPosition: POINT {
                x: self.maximized_at.0,
                y: self.maximized_at.1,
            },
            rcNormalPosition: RECT {
                left: self.restored.left + across,
                top: self.restored.top + down,
                right: self.restored.right + across,
                bottom: self.restored.bottom + down,
            },
        }
    }

    /// A record for tests of the layers above, naming no real window.
    #[cfg(test)]
    pub fn for_test() -> SavedPlacement {
        SavedPlacement {
            flags: 0,
            show_command: 1,
            minimized_at: (0, 0),
            maximized_at: (0, 0),
            restored: ScreenRectangle {
                left: 0,
                top: 0,
                right: 800,
                bottom: 600,
            },
            origin: (0, 0),
        }
    }

    /// The restored rectangle, in physical screen pixels.
    pub fn restored(&self) -> ScreenRectangle {
        let (across, down) = self.origin;
        ScreenRectangle {
            left: self.restored.left + across,
            top: self.restored.top + down,
            right: self.restored.right + across,
            bottom: self.restored.bottom + down,
        }
    }
}

/// One window as a snapshot saw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowSnapshot {
    pub window: ForeignWindow,
    pub minimized: bool,
    pub maximized: bool,
    pub topmost: bool,
    /// On another virtual desktop.
    pub cloaked: bool,
    pub hung: bool,
    /// Its visible frame now, in physical screen pixels.
    pub frame: Option<ScreenRectangle>,
    /// The device name of the screen holding most of it.
    pub screen: Option<String>,
    pub placement: Option<SavedPlacement>,
}

/// Every tracked window, top of the z-order first.
pub fn snapshot_windows() -> Vec<WindowSnapshot> {
    let origin = workspace_origin();
    let mut handles: Vec<isize> = Vec::new();
    // SAFETY: the callback receives the vector's address for the duration of
    // the call and only pushes into it.
    unsafe {
        let _ = EnumWindows(
            Some(receive_window),
            LPARAM(&mut handles as *mut Vec<isize> as isize),
        );
    }
    handles
        .into_iter()
        .filter_map(|bits| snapshot_of(HWND(bits as *mut core::ffi::c_void), origin))
        .collect()
}

unsafe extern "system" fn receive_window(window: HWND, context: LPARAM) -> BOOL {
    // SAFETY: `context` is the vector `snapshot_windows` lent for this call.
    let handles = unsafe { &mut *(context.0 as *mut Vec<isize>) };
    handles.push(window.0 as isize);
    BOOL(1)
}

/// One window, when it is one the list tracks.
fn snapshot_of(handle: HWND, origin: (i32, i32)) -> Option<WindowSnapshot> {
    let traits = read_traits(handle);
    if !is_tracked(traits) {
        return None;
    }
    let window = ForeignWindow::from_handle(handle)?;
    let mut record = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    // SAFETY: reads of the window manager's own record of the window; none
    // sends to it.
    let (minimized, maximized, hung, extended, placed) = unsafe {
        (
            IsIconic(handle).as_bool(),
            IsZoomed(handle).as_bool(),
            IsHungAppWindow(handle).as_bool(),
            GetWindowLongPtrW(handle, GWL_EXSTYLE) as u32,
            GetWindowPlacement(handle, &mut record).is_ok(),
        )
    };
    Some(WindowSnapshot {
        window,
        minimized,
        maximized,
        topmost: extended & WS_EX_TOPMOST.0 != 0,
        cloaked: traits.cloaked,
        hung,
        frame: visible_rect(handle),
        screen: screen_of(handle),
        placement: placed.then(|| SavedPlacement::from_record(&record, origin)),
    })
}

/// The primary screen's work-area corner, which restored rectangles are
/// measured from.
pub(in crate::platform) fn workspace_origin() -> (i32, i32) {
    enumerate_monitors()
        .ok()
        .and_then(|monitors| monitors.into_iter().find(|monitor| monitor.is_primary))
        .map_or((0, 0), |monitor| {
            (monitor.work_area.left, monitor.work_area.top)
        })
}
