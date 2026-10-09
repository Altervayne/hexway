//! Monitor enumeration and geometry, exposed as safe types with no raw handles
//! or `unsafe` escaping the module. The multi-monitor foundation: callers get
//! plain values they can reason about without touching the `windows` crate.

// -- Std Imports --
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;

// -- Windows Imports --
use windows::Win32::Foundation::{LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MONITORINFOEXW, MonitorFromPoint, MonitorFromWindow,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetDesktopWindow, GetForegroundWindow, GetShellWindow, MONITORINFOF_PRIMARY,
};
use windows::core::BOOL;

// -- Crate Imports --
use super::window::WindowHandle;
use super::{Error, most_recent_error_code};

// #######################
// # Safe geometry types #
// #######################

/// A rectangle in virtual-screen coordinates, expressed in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenRectangle {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl ScreenRectangle {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// A connected display monitor and its geometry, captured as safe values. No
/// `HMONITOR` or other raw handle escapes this module; everything above the
/// platform boundary sees only this.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Monitor {
    /// The display device name (for example `\\.\DISPLAY1`), used as a stable
    /// key to correlate a monitor with its docking preference.
    pub device_name: String,
    /// The full monitor rectangle.
    pub bounds: ScreenRectangle,
    /// The usable rectangle, excluding space already reserved by other appbars.
    pub work_area: ScreenRectangle,
    /// Whether this is the primary monitor.
    pub is_primary: bool,
    /// The monitor's effective DPI (dots per inch); 96 == 100 % scale.
    pub dpi: u32,
}

// ###############
// # Enumeration #
// ###############

/// Enumerate every connected display monitor and return its geometry as safe
/// values, in the order the system reports them.
pub fn enumerate_monitors() -> Result<Vec<Monitor>, Error> {
    let mut collection = MonitorCollection {
        monitors: Vec::new(),
        failure: None,
    };

    // SAFETY: `receive_monitor` is a valid callback of the required signature.
    // `collection` lives on this stack frame and outlives the synchronous
    // EnumDisplayMonitors call, so the pointer handed through `LPARAM` is valid
    // for the entire duration the callback may run.
    let enumeration_succeeded = unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(receive_monitor),
            LPARAM(&mut collection as *mut MonitorCollection as isize),
        )
    };

    // A failure recorded inside the callback takes precedence: it is the more
    // specific cause and is why the callback asked enumeration to stop.
    if let Some(failure) = collection.failure {
        return Err(failure);
    }
    if !enumeration_succeeded.as_bool() {
        return Err(Error::MonitorEnumerationFailed(most_recent_error_code()));
    }
    Ok(collection.monitors)
}

impl WindowHandle {
    /// The work area of the monitor this window sits on (or is nearest to), read
    /// at the call: it moves with other appbars, the taskbar's auto-hide, and
    /// display changes, so a stored copy goes stale. `None` when the system
    /// cannot report it.
    pub fn monitor_work_area(self) -> Option<ScreenRectangle> {
        // SAFETY: a valid window; the nearest-monitor flag always yields one.
        let monitor_handle = unsafe { MonitorFromWindow(self.hwnd(), MONITOR_DEFAULTTONEAREST) };
        let mut information = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: a monitor handle from the system and a correctly sized
        // MONITORINFO with `cbSize` set.
        let queried = unsafe { GetMonitorInfoW(monitor_handle, &mut information) };
        queried
            .as_bool()
            .then(|| screen_rectangle_from(information.rcWork))
    }

    /// The device name of the monitor this window sits on (or is nearest to),
    /// read at the call.
    pub fn monitor_device_name(self) -> Option<String> {
        // SAFETY: a valid window; the nearest-monitor flag always yields one.
        let monitor_handle = unsafe { MonitorFromWindow(self.hwnd(), MONITOR_DEFAULTTONEAREST) };
        let mut information = MONITORINFOEXW::default();
        information.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        // SAFETY: a monitor handle from the system and a correctly sized
        // MONITORINFOEXW with `cbSize` set.
        let queried = unsafe {
            GetMonitorInfoW(
                monitor_handle,
                &mut information as *mut MONITORINFOEXW as *mut MONITORINFO,
            )
        };
        queried
            .as_bool()
            .then(|| device_name_from(&information.szDevice))
    }
}

/// Accumulates monitors across callback invocations, plus the first failure if
/// one occurs. Passed to the callback by pointer through `LPARAM`.
struct MonitorCollection {
    monitors: Vec<Monitor>,
    failure: Option<Error>,
}

/// The `EnumDisplayMonitors` callback. Invoked once per monitor on the calling
/// thread, synchronously, for the duration of the enumerate call.
unsafe extern "system" fn receive_monitor(
    monitor_handle: HMONITOR,
    _device_context: HDC,
    _clip_rectangle: *mut RECT,
    application_data: LPARAM,
) -> BOOL {
    // SAFETY: `application_data` carries the pointer to the `MonitorCollection`
    // established in `enumerate_monitors`, valid for the whole enumeration.
    let collection = unsafe { &mut *(application_data.0 as *mut MonitorCollection) };

    let mut information = MONITORINFOEXW::default();
    information.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;

    // SAFETY: `monitor_handle` is the valid handle the system passed in, and
    // `information` is a correctly sized MONITORINFOEXW with `cbSize` set.
    let query_succeeded = unsafe {
        GetMonitorInfoW(
            monitor_handle,
            &mut information as *mut MONITORINFOEXW as *mut MONITORINFO,
        )
    };

    if !query_succeeded.as_bool() {
        collection.failure = Some(Error::MonitorInformationUnavailable(most_recent_error_code()));
        // Returning false stops enumeration; we already have the failure.
        return BOOL(0);
    }

    let dpi = effective_dpi_for_monitor(monitor_handle);
    collection
        .monitors
        .push(monitor_from_information(&information, dpi));
    // Returning true continues enumeration with the next monitor.
    BOOL(1)
}

// ###########
// # Helpers #
// ###########

fn monitor_from_information(information: &MONITORINFOEXW, dpi: u32) -> Monitor {
    Monitor {
        device_name: device_name_from(&information.szDevice),
        bounds: screen_rectangle_from(information.monitorInfo.rcMonitor),
        work_area: screen_rectangle_from(information.monitorInfo.rcWork),
        is_primary: information.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        dpi,
    }
}

/// Query a monitor's effective DPI. Falls back to the standard 96 dpi if the
/// query fails, which it should not under Per-Monitor-V2 awareness.
fn effective_dpi_for_monitor(monitor_handle: HMONITOR) -> u32 {
    let mut dots_per_inch_horizontal: u32 = 0;
    let mut dots_per_inch_vertical: u32 = 0;
    // SAFETY: a valid monitor handle; the out-params receive the effective DPI.
    let query = unsafe {
        GetDpiForMonitor(
            monitor_handle,
            MDT_EFFECTIVE_DPI,
            &mut dots_per_inch_horizontal,
            &mut dots_per_inch_vertical,
        )
    };
    // Pixels are square, so the horizontal DPI is authoritative.
    if query.is_ok() && dots_per_inch_horizontal != 0 {
        dots_per_inch_horizontal
    } else {
        96
    }
}

fn screen_rectangle_from(rectangle: RECT) -> ScreenRectangle {
    ScreenRectangle {
        left: rectangle.left,
        top: rectangle.top,
        right: rectangle.right,
        bottom: rectangle.bottom,
    }
}

/// Decode a null-terminated fixed-size UTF-16 device-name buffer into a String.
pub(super) fn device_name_from(buffer: &[u16; 32]) -> String {
    let length = buffer
        .iter()
        .position(|&code_unit| code_unit == 0)
        .unwrap_or(buffer.len());
    OsString::from_wide(&buffer[..length])
        .to_string_lossy()
        .into_owned()
}

// ##################
// # Active monitor #
// ##################

/// The monitor the person is working on: the one holding the foreground
/// window, or the cursor's when no window is in front (the desktop). `None`
/// when the system reports nothing.
pub fn active_monitor() -> Option<Monitor> {
    // SAFETY: plain queries; a null or shell window falls back to the cursor.
    let monitor_handle = unsafe {
        let foreground = GetForegroundWindow();
        let shell = GetShellWindow();
        if !foreground.0.is_null() && foreground != shell && foreground != GetDesktopWindow() {
            MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST)
        } else {
            let mut cursor = POINT::default();
            GetCursorPos(&mut cursor).ok()?;
            MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST)
        }
    };
    let mut information = MONITORINFOEXW::default();
    information.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: a monitor handle from the system and a correctly sized
    // MONITORINFOEXW with `cbSize` set.
    let queried = unsafe {
        GetMonitorInfoW(
            monitor_handle,
            &mut information as *mut MONITORINFOEXW as *mut MONITORINFO,
        )
    };
    queried.as_bool().then(|| {
        monitor_from_information(&information, effective_dpi_for_monitor(monitor_handle))
    })
}
