//! The Win32 boundary. Together with `render`, one of the two places that import
//! the `windows` crate and write `unsafe`. Everything in `ui`, `app`, and
//! `config` works against the safe types and functions re-exported here; raw
//! `HWND`s, `SHAppBarMessage`, and the message pump never leak into them.

// -- Std Imports --
use std::error::Error as StandardError;
use std::fmt::{self, Display, Formatter};

// -- Windows Imports --
use windows::Win32::Foundation::GetLastError;
use windows::Win32::System::SystemInformation::{
    GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};

// Submodules.
mod appbar;
mod input;
mod launch;
mod message_loop;
mod monitor;
mod window;

// Re-exported safe boundary API: the layers above touch these, never windows-rs.
pub use appbar::{AppbarReservation, reserve_appbar_space};
pub use input::{MouseButton, MouseEvent, PhysicalPoint};
pub use launch::launch_application;
pub use message_loop::{
    WakeupPostError, WindowEventHandler, WorkerMessage, WorkerPoster, run_message_loop,
};
pub use monitor::{Monitor, ScreenRectangle, enumerate_monitors};
pub use window::{
    PhysicalSize, TimerId, Window, WindowHandle, create_bar_window,
    enable_per_monitor_dpi_awareness,
};

// ##############
// # Local time #
// ##############

/// The local wall-clock time, as safe components. `std` has no local-time API,
/// so the platform boundary provides this for `ui` (which stays windows-rs-free).
pub struct LocalTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

/// The current local time. Infallible: `GetLocalTime` always returns a value.
pub fn current_local_time() -> LocalTime {
    // SAFETY: returns this thread's local wall-clock time.
    let system_time = unsafe { GetLocalTime() };
    LocalTime {
        hour: system_time.wHour as u8,
        minute: system_time.wMinute as u8,
        second: system_time.wSecond as u8,
    }
}

// ###############
// # Memory load #
// ###############

/// The system-wide memory load as a percentage in `0..=100` — the figure Task
/// Manager labels "In use". `std` has no memory-pressure API, so the platform
/// boundary provides this for a background worker to sample while staying
/// windows-rs-free, just as `ui` reads `current_local_time` today.
pub fn sample_system_memory_load() -> u8 {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `status` is a correctly sized MEMORYSTATUSEX with `dwLength` set;
    // GlobalMemoryStatusEx fills it in place from this thread's request.
    let query = unsafe { GlobalMemoryStatusEx(&mut status) };
    // The call can only fail on a malformed request, which the fixed `dwLength`
    // above rules out. On the impossible failure, report no load rather than
    // propagate an error a caller cannot act on — a lost sample is harmless, and
    // `dwMemoryLoad` is documented in `0..=100`, so the narrowing never truncates.
    if query.is_ok() {
        status.dwMemoryLoad as u8
    } else {
        0
    }
}

// ###########
// # Helpers #
// ###########

/// The most recent Win32 thread-error code, for attaching to error variants.
pub(super) fn most_recent_error_code() -> u32 {
    // SAFETY: GetLastError only reads this thread's last-error value.
    unsafe { GetLastError().0 }
}

// #########
// # Error #
// #########
//
// The platform boundary's error enum. Every fallible Win32 call surfaces here as
// a variant carrying enough diagnostic detail (the Win32 error code) without
// exposing any windows-rs type upward. Composes into `crate::Error`.

#[derive(Debug)]
pub enum Error {
    MonitorEnumerationFailed(u32),
    MonitorInformationUnavailable(u32),
    NoMonitorsAvailable,
    DpiAwarenessConfigurationFailed(u32),
    WindowClassRegistrationFailed(u32),
    WindowCreationFailed(u32),
    AppbarRegistrationFailed,
    TimerRegistrationFailed(u32),
    MessageLoopFailed(u32),
    ApplicationLaunchFailed(u32),
}

impl Display for Error {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Error::MonitorEnumerationFailed(error_code) => write!(
                formatter,
                "monitor enumeration failed (win32 error 0x{error_code:08X})"
            ),
            Error::MonitorInformationUnavailable(error_code) => write!(
                formatter,
                "monitor information unavailable (win32 error 0x{error_code:08X})"
            ),
            Error::NoMonitorsAvailable => write!(formatter, "no monitors available"),
            Error::DpiAwarenessConfigurationFailed(error_code) => write!(
                formatter,
                "dpi awareness configuration failed (win32 error 0x{error_code:08X})"
            ),
            Error::WindowClassRegistrationFailed(error_code) => write!(
                formatter,
                "window class registration failed (win32 error 0x{error_code:08X})"
            ),
            Error::WindowCreationFailed(error_code) => write!(
                formatter,
                "window creation failed (win32 error 0x{error_code:08X})"
            ),
            Error::AppbarRegistrationFailed => write!(formatter, "appbar registration failed"),
            Error::TimerRegistrationFailed(error_code) => write!(
                formatter,
                "timer registration failed (win32 error 0x{error_code:08X})"
            ),
            Error::MessageLoopFailed(error_code) => write!(
                formatter,
                "message loop failed (win32 error 0x{error_code:08X})"
            ),
            Error::ApplicationLaunchFailed(error_code) => write!(
                formatter,
                "application launch failed (win32 error 0x{error_code:08X})"
            ),
        }
    }
}

impl StandardError for Error {}
