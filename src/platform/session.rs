//! Workstation session actions behind safe functions. Only the lock action
//! exists today; its `unsafe` and windows-rs use stays here, and the layer above
//! calls a plain `Result`-returning function that names no windows-rs type.

// -- Windows Imports --
use windows::Win32::System::Shutdown::LockWorkStation;

// -- Crate Imports --
use super::{Error, most_recent_error_code};

/// Lock the workstation — the same action as Win+L or the security screen's
/// "Lock". It is not destructive: nothing is closed and no session ends, only the
/// screen is secured until the user signs back in. On failure the call sets the
/// thread's last-error, surfaced here as `WorkstationLockFailed`.
pub fn lock_workstation() -> Result<(), Error> {
    // SAFETY: a parameterless system call that locks the current session; it
    // touches no memory we own and reports failure through the last-error.
    let outcome = unsafe { LockWorkStation() };
    outcome.map_err(|_| Error::WorkstationLockFailed(most_recent_error_code()))
}
