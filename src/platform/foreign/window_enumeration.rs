//! Reading other processes' windows as the window list sees them: one window
//! by its handle bits, every tracked window in z-order (top first) for a full
//! reconcile, and the foreground window. Every read here is one that never
//! sends to the window, so a hung app cannot hold the UI thread.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MONITORINFOEXW, MonitorFromWindow,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GA_ROOT, GetAncestor, GetForegroundWindow, IsWindow};
use windows::core::BOOL;

// -- Crate Imports --
use super::foreign_window::{ForeignWindow, WindowFlags, process_of};
use super::taskbar_rule::{badge_window_verdict, is_tracked, read_traits};
use crate::platform::monitor::device_name_from;

// ###########
// # Reading #
// ###########

/// One tracked window as the list reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowReading {
    pub window: ForeignWindow,
    /// On another virtual desktop, or a suspended Store frame: tracked, not
    /// listed.
    pub cloaked: bool,
    pub title: String,
    pub class_name: String,
    pub flags: WindowFlags,
    /// The device name of the screen holding most of it.
    pub screen: Option<String>,
}

/// The window whose handle has `bits`, when it is one the list tracks.
pub fn read_window(bits: isize) -> Option<WindowReading> {
    read_handle(HWND(bits as *mut core::ffi::c_void))
}

fn read_handle(handle: HWND) -> Option<WindowReading> {
    // SAFETY: `IsWindow` takes any value.
    if !unsafe { IsWindow(Some(handle)) }.as_bool() {
        return None;
    }
    let traits = read_traits(handle);
    if !is_tracked(traits) {
        return None;
    }
    let window = ForeignWindow::from_handle(handle)?;
    Some(WindowReading {
        window,
        cloaked: traits.cloaked,
        title: window.title(),
        class_name: window.class_name(),
        flags: window.flags(),
        screen: screen_of(handle),
    })
}

/// Every tracked window, top of the z-order first.
pub fn enumerate_windows() -> Vec<WindowReading> {
    top_level_handles().into_iter().filter_map(read_window).collect()
}

/// Every top-level window the list tracks, by its handle bits, Hexway's own
/// left out; nothing else is read of them.
pub(in crate::platform) fn tracked_handles() -> Vec<isize> {
    let mut handles = top_level_handles();
    handles.retain(|bits| is_tracked(read_traits(HWND(*bits as *mut core::ffi::c_void))));
    handles
}

/// Every top-level window by its handle bits, top of the z-order first;
/// nothing is read of them.
pub(in crate::platform) fn top_level_handles() -> Vec<isize> {
    let mut handles: Vec<isize> = Vec::new();
    // SAFETY: the callback receives the vector's address for the duration of
    // the call and only pushes into it.
    unsafe {
        let _ = EnumWindows(Some(receive_window), LPARAM(&mut handles as *mut Vec<isize> as isize));
    }
    handles
}

/// Whether the badge calls for the window `bits` name are taken: a live
/// top-level window the list would track, shown or not, never one of
/// Hexway's. Answers whether it is shown, or the reason it is refused.
pub(in crate::platform) fn check_badge_window(bits: isize) -> Result<bool, &'static str> {
    let handle = HWND(bits as *mut core::ffi::c_void);
    // SAFETY: `IsWindow` and `GetAncestor` take any value and read locally.
    let root = unsafe { IsWindow(Some(handle)).as_bool().then(|| GetAncestor(handle, GA_ROOT)) };
    badge_window_verdict(root.is_some(), root == Some(handle), read_traits(handle))
}

unsafe extern "system" fn receive_window(window: HWND, context: LPARAM) -> BOOL {
    // SAFETY: `context` is the vector `top_level_handles` lent for this call.
    let handles = unsafe { &mut *(context.0 as *mut Vec<isize>) };
    handles.push(window.0 as isize);
    BOOL(1)
}

/// What is in front now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Foreground {
    Nothing,
    /// One of Hexway's own windows: Start, a picker, a menu.
    Hexway,
    /// Another process's window, by its handle bits.
    Window(isize),
}

/// What is in front now, read at once: a click's rules use what was active at
/// its press, before any event about it could arrive.
pub fn foreground() -> Foreground {
    // SAFETY: parameterless queries.
    let (window, own) = unsafe { (GetForegroundWindow(), GetCurrentProcessId()) };
    if window.0.is_null() {
        return Foreground::Nothing;
    }
    if process_of(window) == Some(own) {
        Foreground::Hexway
    } else {
        Foreground::Window(window.0 as isize)
    }
}

/// The window in front now, Hexway's own included, by its handle bits; 0 for
/// none.
pub fn front_window() -> isize {
    // SAFETY: a parameterless query.
    unsafe { GetForegroundWindow() }.0 as isize
}

/// Whether the window with `bits` is the desktop itself: the shell's window,
/// or one of the desktop's own windows behind its icons (`Progman`,
/// `WorkerW`). Read without sending the window anything.
pub fn is_desktop_window(bits: isize) -> bool {
    read_traits(HWND(bits as *mut core::ffi::c_void)).is_shell
}

/// Whether the window with `bits` is one of Hexway's own.
pub fn is_hexway_window(bits: isize) -> bool {
    // SAFETY: a parameterless query; `process_of` takes any handle value.
    let own = unsafe { GetCurrentProcessId() };
    process_of(HWND(bits as *mut core::ffi::c_void)) == Some(own)
}

/// The device name of the screen holding most of `window`.
pub(in crate::platform) fn screen_of(window: HWND) -> Option<String> {
    // SAFETY: the nearest-monitor flag always yields a monitor; the info is
    // sized with `cbSize` set.
    unsafe {
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        let mut information = MONITORINFOEXW::default();
        information.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let queried = GetMonitorInfoW(
            monitor,
            &mut information as *mut MONITORINFOEXW as *mut MONITORINFO,
        );
        queried
            .as_bool()
            .then(|| device_name_from(&information.szDevice))
    }
}
