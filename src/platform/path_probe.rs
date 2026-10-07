//! Whether a path a tile opens is there. A network path is never touched: a
//! dead share can block a file query for tens of seconds, so its answer is
//! unknown and the tile draws as usual. A bare program name resolves through
//! `PATH` and `App Paths` at launch, so it is unknown here too.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::core::PCWSTR;

// -- Crate Imports --
use super::environment::expand_environment_variables;

// `GetDriveTypeW` results, defined locally: their bindings live behind a
// feature this crate does not pull in.
const DRIVE_NO_ROOT_DIR: u32 = 1;
const DRIVE_REMOTE: u32 = 4;

/// What a probe found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathPresence {
    Present,
    Missing,
    /// The drive the path is on is not connected.
    DriveUnavailable,
    /// Not checked: a network path, or a name the shell resolves.
    Unknown,
}

/// Probe one path. Blocking file I/O: call it off the UI thread.
pub fn probe_path(raw_path: &str) -> PathPresence {
    let path = expand_environment_variables(raw_path.trim());
    if path.starts_with("\\\\") {
        return PathPresence::Unknown;
    }
    let bytes = path.as_bytes();
    let has_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    if !has_drive {
        return PathPresence::Unknown;
    }
    let root: Vec<u16> = format!("{}:\\", bytes[0] as char)
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `root` is a NUL-terminated wide string that outlives the call.
    let drive_type = unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) };
    match drive_type {
        DRIVE_REMOTE => PathPresence::Unknown,
        DRIVE_NO_ROOT_DIR => PathPresence::DriveUnavailable,
        _ if Path::new(&path).exists() => PathPresence::Present,
        _ => PathPresence::Missing,
    }
}
