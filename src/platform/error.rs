//! The platform boundary's error enum. Every fallible Win32 call surfaces here
//! as a variant carrying enough diagnostic detail (the Win32 error code)
//! without exposing any windows-rs type upward. Composes into `crate::Error`.

// -- Std Imports --
use std::error::Error as StandardError;
use std::fmt::{self, Display, Formatter};

#[derive(Debug)]
pub enum Error {
    MonitorEnumerationFailed(u32),
    MonitorInformationUnavailable(u32),
    NoMonitorsAvailable,
    DpiAwarenessConfigurationFailed(u32),
    WindowClassRegistrationFailed(u32),
    WindowCreationFailed(u32),
    AppbarRegistrationFailed,
    ShellNotReady,
    TimerRegistrationFailed(u32),
    MessageLoopFailed(u32),
    SignOutFailed(u32),
    ClipboardFailed(u32),
    WorkstationLockFailed(u32),
    SystemPanelFailed(u32),
    SwitchUserFailed(u32),
    SuspendFailed(u32),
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
            Error::ShellNotReady => write!(formatter, "Explorer's taskbar did not answer appbar calls in time"),
            Error::TimerRegistrationFailed(error_code) => write!(
                formatter,
                "timer registration failed (win32 error 0x{error_code:08X})"
            ),
            Error::MessageLoopFailed(error_code) => write!(
                formatter,
                "message loop failed (win32 error 0x{error_code:08X})"
            ),
            Error::SignOutFailed(error_code) => write!(
                formatter,
                "sign out failed (win32 error 0x{error_code:08X})"
            ),
            Error::ClipboardFailed(error_code) => write!(
                formatter,
                "clipboard access failed (win32 error 0x{error_code:08X})"
            ),
            Error::WorkstationLockFailed(error_code) => write!(
                formatter,
                "workstation lock failed (win32 error 0x{error_code:08X})"
            ),
            Error::SystemPanelFailed(error_code) => write!(
                formatter,
                "the panel did not open (win32 error 0x{error_code:08X})"
            ),
            Error::SwitchUserFailed(error_code) => {
                write!(formatter, "switch user failed (win32 error 0x{error_code:08X})")
            }
            Error::SuspendFailed(error_code) => {
                write!(formatter, "sleep failed (win32 error 0x{error_code:08X})")
            }
        }
    }
}

impl StandardError for Error {}
