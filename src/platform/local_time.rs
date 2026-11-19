//! The local wall-clock time and date, as safe components. `std` has no
//! local-time API, so the platform boundary provides this and `app` hands it on.

// -- Windows Imports --
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount64};

/// The local wall-clock time and date.
pub struct LocalTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub day: u8,
    /// 1 for January.
    pub month: u8,
    /// 0 for Sunday.
    pub day_of_week: u8,
    pub year: u16,
}

/// Milliseconds since Windows booted. Infallible.
pub fn milliseconds_since_boot() -> u64 {
    // SAFETY: reads the system's tick counter.
    unsafe { GetTickCount64() }
}

/// The current local time. Infallible: `GetLocalTime` always returns a value.
pub fn current_local_time() -> LocalTime {
    // SAFETY: returns this thread's local wall-clock time.
    let system_time = unsafe { GetLocalTime() };
    LocalTime {
        hour: system_time.wHour as u8,
        minute: system_time.wMinute as u8,
        second: system_time.wSecond as u8,
        day: system_time.wDay as u8,
        month: system_time.wMonth as u8,
        day_of_week: system_time.wDayOfWeek as u8,
        year: system_time.wYear,
    }
}
