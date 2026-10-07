//! Workstation session actions behind safe functions: lock and sign out. Their
//! `unsafe` and windows-rs use stays here, and the layer above calls a plain
//! `Result`-returning function that names no windows-rs type. Restarting and
//! shutting down go through `shutdown.exe`, a launch, which enables its own
//! privilege.

// -- Windows Imports --
use windows::Win32::System::Shutdown::{
    EWX_LOGOFF, ExitWindowsEx, LockWorkStation, SHTDN_REASON_FLAG_PLANNED, SHTDN_REASON_MAJOR_OTHER,
};

// -- Crate Imports --
use super::{Error, most_recent_error_code};

/// Lock the workstation: the same action as Win+L or the security screen's
/// "Lock". It is not destructive: nothing is closed and no session ends, only the
/// screen is secured until the user signs back in. On failure the call sets the
/// thread's last-error, surfaced here as `WorkstationLockFailed`.
pub fn lock_workstation() -> Result<(), Error> {
    // SAFETY: a parameterless system call that locks the current session; it
    // touches no memory we own and reports failure through the last-error.
    let outcome = unsafe { LockWorkStation() };
    outcome.map_err(|_| Error::WorkstationLockFailed(most_recent_error_code()))
}

/// Sign the person out. Windows asks every application to close and may show
/// its own list of programs that block; the call itself returns at once.
pub fn sign_out() -> Result<(), Error> {
    // SAFETY: a system call with constant flags; it touches no memory we own.
    let outcome = unsafe {
        ExitWindowsEx(
            EWX_LOGOFF,
            SHTDN_REASON_MAJOR_OTHER | SHTDN_REASON_FLAG_PLANNED,
        )
    };
    outcome.map_err(|_| Error::SignOutFailed(most_recent_error_code()))
}
