//! What Windows allows of the account's session actions: the policies that
//! turn Switch user, Lock and Sign out off, and the one that hides Control
//! Panel (registry DWORDs, read on the imagery worker), and where the
//! session runs (a remote session, safe mode),
//! which the UI thread reads when a menu opens: two system metrics, no I/O.

// -- Windows Imports --
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CLEANBOOT, SM_REMOTESESSION};

// -- Crate Imports --
use crate::platform::registry_read::{Hive, dword};

const SYSTEM_POLICIES: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\System";
const EXPLORER_POLICIES: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer";

/// The session actions a policy turns off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SessionPolicies {
    /// `HideFastUserSwitching`, for the machine.
    pub switch_user_hidden: bool,
    /// `DisableLockWorkstation`, for the person.
    pub lock_disabled: bool,
    /// `StartMenuLogOff`, for the person.
    pub sign_out_removed: bool,
    /// `NoControlPanel`, for the person or the machine: Control Panel would
    /// only show Windows' own restriction box.
    pub control_panel_hidden: bool,
}

/// Where the session runs now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SessionPlace {
    pub remote: bool,
    pub safe_mode: bool,
}

/// Read the policies. Absent values leave every action on.
pub fn read_session_policies() -> SessionPolicies {
    let set = |hive, key, value| dword(hive, key, value).is_some_and(|value| value != 0);
    SessionPolicies {
        switch_user_hidden: set(Hive::Machine, SYSTEM_POLICIES, "HideFastUserSwitching"),
        lock_disabled: set(Hive::User, SYSTEM_POLICIES, "DisableLockWorkstation"),
        sign_out_removed: set(Hive::User, EXPLORER_POLICIES, "StartMenuLogOff"),
        control_panel_hidden: crate::platform::control_panel_turned_off(),
    }
}

/// Whether the session is remote, and whether Windows started in safe mode.
pub fn read_session_place() -> SessionPlace {
    // SAFETY: parameterless queries of system metrics.
    let (remote, clean_boot) = unsafe { (GetSystemMetrics(SM_REMOTESESSION), GetSystemMetrics(SM_CLEANBOOT)) };
    SessionPlace {
        remote: remote != 0,
        safe_mode: clean_boot != 0,
    }
}
