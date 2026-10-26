//! Workstation session actions behind safe functions: lock, switch user, sign
//! out, sleep and hibernate. Their `unsafe` and windows-rs use stays here, and
//! the layer above calls a plain `Result`-returning function that names no
//! windows-rs type. Restarting and shutting down go through `shutdown.exe`, a
//! launch, which enables its own privilege; sleep enables it here. Whether
//! Windows uses Fast Startup is read here too.

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, HANDLE, LUID};
use windows::Win32::Security::{
    AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, SE_SHUTDOWN_NAME,
    TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::RemoteDesktop::{WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTSDisconnectSession};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::PCWSTR;
use windows::Win32::System::Shutdown::{
    EWX_LOGOFF, ExitWindowsEx, LockWorkStation, SHTDN_REASON_FLAG_PLANNED, SHTDN_REASON_MAJOR_OTHER,
};

// -- Crate Imports --
use super::account::hibernation_ready;
use super::registry_read::{Hive, dword};
use super::{Error, most_recent_error_code};

/// Where Windows keeps whether it shuts down with Fast Startup.
const POWER_KEY: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Power";
const FAST_STARTUP_VALUE: &str = "HiberbootEnabled";

/// Whether Windows shuts down with Fast Startup now, as its own Shut down
/// does: read when asked, never written.
pub fn fast_startup_on() -> bool {
    fast_startup(dword(Hive::Machine, POWER_KEY, FAST_STARTUP_VALUE), hibernation_ready())
}

/// Whether Fast Startup is on from `hiberboot`, the `HiberbootEnabled` value
/// when it reads, and whether the PC can hibernate: Windows hides Fast
/// Startup and shuts down fully without hibernation, whatever the value
/// says. A value that is missing or cannot be read counts as off.
fn fast_startup(hiberboot: Option<u32>, hibernation_ready: bool) -> bool {
    hiberboot.is_some_and(|enabled| enabled != 0) && hibernation_ready
}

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

/// Switch user: the console session disconnects and Windows shows its sign-in
/// screen with the account tiles, as Explorer does it; the session and its
/// apps keep running. Returns at once.
pub fn switch_user() -> Result<(), Error> {
    // SAFETY: the current server and session; no memory we own is touched.
    let outcome = unsafe { WTSDisconnectSession(Some(WTS_CURRENT_SERVER_HANDLE), WTS_CURRENT_SESSION, false) };
    outcome.map_err(|_| Error::SwitchUserFailed(most_recent_error_code()))
}

/// Sleep, or hibernate (`hibernate`). The call needs the shutdown privilege,
/// which a person's token holds but leaves off: it is turned on for the call
/// and put back as it was after. Blocking until the PC wakes: never call it
/// on the UI thread.
pub fn suspend(hibernate: bool) -> Result<(), Error> {
    let privilege = ShutdownPrivilege::enable();
    // SAFETY: a system call with plain flags; it touches no memory we own.
    let suspended = unsafe { SetSuspendState(hibernate, false, false) };
    let outcome = match suspended {
        true => Ok(()),
        false => Err(Error::SuspendFailed(most_recent_error_code())),
    };
    drop(privilege);
    outcome
}

/// The shutdown privilege turned on in this process's token, and what it
/// was before, put back on drop. A failure to turn it on leaves the call it
/// serves to fail and say so.
struct ShutdownPrivilege {
    token: HANDLE,
    previous: TOKEN_PRIVILEGES,
}

impl ShutdownPrivilege {
    fn enable() -> Option<ShutdownPrivilege> {
        let mut token = HANDLE::default();
        // SAFETY: the current process's pseudo handle; the token is closed on drop.
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token) }.ok()?;
        let mut held = ShutdownPrivilege {
            token,
            previous: TOKEN_PRIVILEGES::default(),
        };
        let mut luid = LUID::default();
        // SAFETY: the local system and a static privilege name; `luid` is written.
        unsafe { LookupPrivilegeValueW(PCWSTR::null(), SE_SHUTDOWN_NAME, &mut luid) }.ok()?;
        let privileges = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        let mut length = 0u32;
        // SAFETY: the token opened above and one privilege record; the
        // previous state is written into a record of the size passed.
        unsafe {
            AdjustTokenPrivileges(
                token,
                false,
                Some(&privileges),
                size_of::<TOKEN_PRIVILEGES>() as u32,
                Some(&mut held.previous),
                Some(&mut length),
            )
        }
        .ok()?;
        Some(held)
    }
}

impl Drop for ShutdownPrivilege {
    fn drop(&mut self) {
        // SAFETY: the token opened in `enable`; the previous state Windows
        // wrote (no record when the privilege was already on) is put back,
        // then the token is closed once.
        unsafe {
            let _ = AdjustTokenPrivileges(self.token, false, Some(&self.previous), 0, None, None);
            let _ = CloseHandle(self.token);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::fast_startup;

    #[test]
    fn fast_startup_is_on_only_with_its_value_set_and_hibernation_ready() {
        assert!(fast_startup(Some(1), true));
        assert!(!fast_startup(Some(1), false), "hibernation off: Windows shuts down fully");
        assert!(!fast_startup(Some(0), true));
        assert!(!fast_startup(Some(0), false));
        assert!(!fast_startup(None, true), "missing or unreadable counts as off");
        assert!(!fast_startup(None, false));
    }
}
