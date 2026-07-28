//! Opening a target the way the shell would, behind one safe function. All
//! `unsafe` and windows-rs use for launching stays here; the layer above passes a
//! plain `&str` and receives a `Result`.

// -- Std Imports --
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

// -- Windows Imports --
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::UI::Shell::{SEE_MASK_FLAG_NO_UI, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use super::{Error, most_recent_error_code};

/// Open `target` through the shell — an executable, a document, a shortcut, or a
/// protocol, resolved through file associations, `App Paths`, and `PATH` exactly
/// as the shell resolves them. `ShellExecuteExW` keeps the target and any future
/// arguments in separate fields, so no command line is ever assembled and the
/// classic quoting/injection footgun does not exist. The launch is never
/// elevated: the verb is `"open"`, never `"runas"`.
pub fn launch_application(target: &str) -> Result<(), Error> {
    let target = target.trim();
    if target.is_empty() {
        // An empty target never reaches the shell; report it as the not-found it
        // effectively is rather than calling ShellExecuteExW with nothing.
        return Err(Error::ApplicationLaunchFailed(ERROR_FILE_NOT_FOUND.0));
    }

    // NUL-terminated UTF-16, built with std alone so the boundary owns no extra
    // wide-string machinery.
    let file_wide: Vec<u16> = OsStr::new(target)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let mut execute_info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // Suppress the shell's own error dialog: a bad launch from a background
        // click is a logged error, not a modal box the user did not summon.
        fMask: SEE_MASK_FLAG_NO_UI,
        lpVerb: w!("open"),
        lpFile: PCWSTR(file_wide.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };

    // SAFETY: `execute_info` is correctly sized; `lpVerb` and `lpFile` are valid
    // NUL-terminated wide strings that outlive the call, and the owner window is
    // null. On failure the shell sets the thread's last-error.
    let outcome = unsafe { ShellExecuteExW(&mut execute_info) };
    outcome.map_err(|_| Error::ApplicationLaunchFailed(most_recent_error_code()))
}
