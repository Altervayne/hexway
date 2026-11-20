//! The calling thread's last Win32 error code, read right after a call that
//! failed, for the error variants that carry it.

// -- Windows Imports --
use windows::Win32::Foundation::GetLastError;

/// The most recent Win32 thread-error code, for attaching to error variants.
pub(super) fn most_recent_error_code() -> u32 {
    // SAFETY: GetLastError only reads this thread's last-error value.
    unsafe { GetLastError().0 }
}
