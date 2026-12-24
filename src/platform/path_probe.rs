//! Whether a path a tile or a quick command opens is there, and a folder,
//! and what kind of drive a path is on. A network path is never touched: a
//! dead share can block a file query for tens of seconds, so its answer is
//! unknown and the tile draws as usual.
//! A bare program name resolves through `PATH` and `App Paths` at launch, so
//! it is unknown here too.

// -- Std Imports --
use std::ffi::OsString;
use std::io::ErrorKind;
use std::os::windows::ffi::OsStringExt;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::core::PCWSTR;

// -- Crate Imports --
use super::bounded_wait::finished_within;
use crate::config::expand_environment_variables;

// `GetDriveTypeW` results, defined locally: their bindings live behind a
// feature this crate does not pull in.
const DRIVE_NO_ROOT_DIR: u32 = 1;
const DRIVE_FIXED: u32 = 3;
const DRIVE_REMOTE: u32 = 4;

/// The kind of drive a path is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveKind {
    /// A disk Windows counts as fixed, a USB disk among them.
    Fixed,
    /// A share, by name or through a mapped letter.
    Network,
    /// A letter no drive answers to now.
    Missing,
    /// Removable, optical, a RAM disk, or no drive letter at all.
    Other,
}

/// The kind of drive `path` is on, from its letter alone: nothing on the
/// drive is touched.
pub fn drive_kind(path: &str) -> DriveKind {
    // A verbatim path names its drive after the prefix; a verbatim share
    // keeps the share's double backslash.
    let path = path.strip_prefix(r"\\?\").filter(|rest| !rest.starts_with("UNC\\")).unwrap_or(path);
    if path.starts_with("\\\\") {
        return DriveKind::Network;
    }
    match drive_type(path) {
        Some(DRIVE_FIXED) => DriveKind::Fixed,
        Some(DRIVE_REMOTE) => DriveKind::Network,
        Some(DRIVE_NO_ROOT_DIR) => DriveKind::Missing,
        _ => DriveKind::Other,
    }
}

/// What a probe found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathPresence {
    Present,
    /// There, and a folder.
    Folder,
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
    let Some(drive_type) = drive_type(&path) else {
        return PathPresence::Unknown;
    };
    match drive_type {
        DRIVE_REMOTE => PathPresence::Unknown,
        DRIVE_NO_ROOT_DIR => PathPresence::DriveUnavailable,
        _ => match std::fs::metadata(Path::new(&path)) {
            Ok(found) if found.is_dir() => PathPresence::Folder,
            Ok(_) => PathPresence::Present,
            Err(_) => PathPresence::Missing,
        },
    }
}

/// `paths`, in UTF-16, without those that are certainly gone. They are looked
/// at on a thread of their own for `limit` at most, since a disk that sleeps or
/// hangs holds a query far longer; that thread is then left to end by itself. A
/// path not looked at in time stays, as one on a share does.
pub fn drop_missing_paths(paths: Vec<Vec<u16>>, limit: Duration) -> Vec<Vec<u16>> {
    keep_unless(paths, limit, is_gone)
}

fn keep_unless(paths: Vec<Vec<u16>>, limit: Duration, gone: impl Fn(&[u16]) -> bool + Send + 'static) -> Vec<Vec<u16>> {
    let found = Arc::new(Mutex::new(Vec::new()));
    let (looked_at, noted) = (paths.clone(), Arc::clone(&found));
    finished_within(limit, |done| {
        let look = move || {
            for path in looked_at {
                let gone = gone(&path);
                noted.lock().unwrap_or_else(PoisonError::into_inner).push(gone);
            }
            let _ = done.send(());
        };
        let started = std::thread::Builder::new().name("path-look".to_owned()).spawn(look);
        started.map(|_| ()).map_err(|_| windows::core::Error::empty())
    });
    let found = found.lock().unwrap_or_else(PoisonError::into_inner);
    let mut found = found.iter().copied();
    paths.into_iter().filter(|_| !found.next().unwrap_or(false)).collect()
}

/// Whether nothing is at `path`, taken as it is: no variable is expanded.
fn is_gone(path: &[u16]) -> bool {
    let shown = String::from_utf16_lossy(path);
    if is_network_path(&shown) {
        return false;
    }
    let found = std::fs::symlink_metadata(OsString::from_wide(path));
    drive_kind(&shown) == DriveKind::Missing || found.is_err_and(|error| error.kind() == ErrorKind::NotFound)
}

/// Whether a path (`%VAR%` expanded) is on a network share, which no query
/// may touch: a share name, or a drive letter mapped to one. Forward slashes
/// read as backslashes, and a verbatim (`\\?\`) or NT (`\??\`) prefix names
/// its drive or share after it, `UNC\` for a share.
pub fn is_network_path(path: &str) -> bool {
    let path = path.trim().replace('/', "\\");
    let unprefixed = ["\\\\?\\", "\\??\\"].into_iter().find_map(|prefix| path.strip_prefix(prefix));
    let Some(rest) = unprefixed else {
        return path.starts_with("\\\\") || drive_type(&path) == Some(DRIVE_REMOTE);
    };
    let share = rest.get(..4).is_some_and(|head| head.eq_ignore_ascii_case("UNC\\"));
    share || rest.starts_with('\\') || drive_type(rest) == Some(DRIVE_REMOTE)
}

/// The type of the drive a path starts with, or `None` when it starts with
/// no drive letter.
fn drive_type(path: &str) -> Option<u32> {
    let bytes = path.as_bytes();
    let has_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    if !has_drive {
        return None;
    }
    let root: Vec<u16> = format!("{}:\\", bytes[0] as char)
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `root` is a NUL-terminated wide string that outlives the call.
    Some(unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DriveKind, PathPresence, drive_kind, drop_missing_paths, is_network_path, keep_unless, probe_path};
    use crate::config::scratch::ScratchDirectory;
    use std::sync::Mutex;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    fn wide(path: &str) -> Vec<u16> {
        path.encode_utf16().collect()
    }

    #[test]
    fn only_paths_certainly_gone_are_dropped_and_no_name_is_expanded() {
        let scratch = ScratchDirectory::new("missing_paths");
        let at = |name: &str| wide(&scratch.path.join(name).to_string_lossy());
        std::fs::write(scratch.path.join("%TEMP% a.txt"), "").unwrap();
        let (there, folder) = (at("%TEMP% a.txt"), wide(&scratch.path.to_string_lossy()));
        let share = wide(r"\\server\share\a.txt");
        let paths = vec![at("gone.txt"), there.clone(), at(r"gone\b.txt"), folder.clone(), share.clone()];
        assert_eq!(drop_missing_paths(paths, Duration::from_secs(30)), [there, folder, share]);
    }

    #[test]
    fn a_path_not_looked_at_in_time_stays() {
        let (release, held) = channel::<()>();
        let held = Mutex::new(held);
        let gone = move |path: &[u16]| {
            if path == [2] {
                let _ = held.lock().unwrap().recv();
            }
            true
        };
        // The first is found gone, the second holds the look.
        let kept = keep_unless(vec![vec![1], vec![2], vec![3]], Duration::from_secs(1), gone);
        assert_eq!(kept, [vec![2], vec![3]]);
        drop(release);
    }

    #[test]
    fn a_share_is_network_however_it_is_spelled_and_a_prefixed_local_drive_is_not() {
        let shares = [
            r"\\host\share\app.exe",
            "//host/share/app.exe",
            r"\\?\UNC\host\share\app.exe",
            r"\??\UNC\host\share\app.exe",
            r"\\?\unc\host\share\app.exe",
            "//?/UNC/host/share/app.exe",
            r"\??\\\host\share\app.exe",
            r"  \\host\share\app.exe",
        ];
        for share in shares {
            assert!(is_network_path(share), "{share}");
        }
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_owned());
        for local in [format!(r"{system}\Windows"), format!(r"\\?\{system}\Windows"), format!(r"\??\{system}\Windows"), format!("{system}/Windows")] {
            assert!(!is_network_path(&local), "{local}");
        }
    }

    #[test]
    fn a_folder_probes_as_a_folder_and_a_file_as_present() {
        assert_eq!(probe_path(r"%SystemRoot%\System32"), PathPresence::Folder);
        assert_eq!(probe_path(r"%SystemRoot%\System32\notepad.exe"), PathPresence::Present);
        assert_eq!(probe_path(r"%SystemRoot%\System32\no such hexway file.txt"), PathPresence::Missing);
        assert_eq!(probe_path(r"\\server\share\Hexway"), PathPresence::Unknown, "a share is never touched");
        for program in [r"\\server\share\tool.exe", r"\\?\UNC\server\share\tool.exe"] {
            assert_eq!(probe_path(program), PathPresence::Unknown, "a program on a share is never read: {program}");
        }
    }

    #[test]
    fn a_share_is_network_by_its_name_and_the_system_drive_is_fixed() {
        assert_eq!(drive_kind(r"\\server\share\Hexway"), DriveKind::Network);
        assert_eq!(drive_kind(r"\\?\UNC\server\share\Hexway"), DriveKind::Network);
        assert_eq!(drive_kind("Hexway"), DriveKind::Other, "no drive letter");
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_owned());
        assert_eq!(drive_kind(&format!(r"{system}\Windows")), DriveKind::Fixed);
        assert_eq!(drive_kind(&format!(r"\\?\{system}\Windows")), DriveKind::Fixed);
    }
}
