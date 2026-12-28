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
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::UI::Shell::AssocIsDangerous;
use windows::core::{HSTRING, PCWSTR};

// -- Crate Imports --
use super::bounded_wait::{CALL_LIMIT, finished_within};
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

/// What a look at a file found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeenFile {
    pub presence: PathPresence,
    /// Its size, for a file.
    pub bytes: Option<u64>,
    /// When a file was last written, in 100 ns since 1601.
    pub written: Option<u64>,
}

/// Look at each of `paths`, taken as it is: no variable is expanded, and
/// nothing on a network is touched. They are looked at on a thread of their
/// own for a few seconds at most, as `drop_missing_paths` does; one not looked
/// at in time is unknown.
pub fn look_at_files(paths: Vec<PathBuf>) -> Vec<(PathBuf, SeenFile)> {
    look_within(paths, CALL_LIMIT, look_at)
}

/// Whether Windows calls files that end in `ending`, written without its dot,
/// dangerous to open, by its own list and the policies set here. No file is
/// touched, but it reads the registry: call it off the UI thread.
pub fn is_dangerous_ending(ending: &str) -> bool {
    // SAFETY: the string is NUL-terminated and outlives the call, which reads
    // it alone.
    unsafe { AssocIsDangerous(&HSTRING::from(format!(".{ending}"))) }.as_bool()
}

/// The system's error for `path`, taken as it is, when it is not there. One
/// that says nothing else of itself, as where access is denied, may well be.
/// Blocking file I/O: call it off the UI thread.
pub fn not_found_code(path: &str) -> Option<u32> {
    let error = std::fs::metadata(path).err().filter(says_not_there)?;
    Some(error.raw_os_error().map_or(ERROR_FILE_NOT_FOUND.0, |code| code as u32))
}

/// Whether `error`, from a look at a path, says that nothing is there.
fn says_not_there(error: &std::io::Error) -> bool {
    matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

fn look_within(paths: Vec<PathBuf>, limit: Duration, look: impl Fn(&Path) -> SeenFile + Send + 'static) -> Vec<(PathBuf, SeenFile)> {
    let found = answers_within(paths.clone(), limit, move |path: &PathBuf| look(path));
    let unknown = SeenFile { presence: PathPresence::Unknown, bytes: None, written: None };
    let found = found.into_iter().chain(std::iter::repeat(unknown));
    paths.into_iter().zip(found).collect()
}

fn look_at(path: &Path) -> SeenFile {
    let shown = path.to_string_lossy();
    let presence = |presence| SeenFile { presence, bytes: None, written: None };
    if is_network_path(&shown) {
        return presence(PathPresence::Unknown);
    }
    if drive_kind(&shown) == DriveKind::Missing {
        return presence(PathPresence::DriveUnavailable);
    }
    match std::fs::metadata(path) {
        Ok(found) if found.is_dir() => presence(PathPresence::Folder),
        Ok(found) => SeenFile { presence: PathPresence::Present, bytes: Some(found.len()), written: Some(found.last_write_time()) },
        Err(error) if says_not_there(&error) => presence(PathPresence::Missing),
        // Something is there that says nothing of itself, or a drive that
        // does not answer.
        Err(_) => presence(PathPresence::Unknown),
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
    let mut found = answers_within(paths.clone(), limit, move |path: &Vec<u16>| gone(path)).into_iter();
    paths.into_iter().filter(|_| !found.next().unwrap_or(false)).collect()
}

/// What `ask` says of each of `paths`, in order, as far as it came within
/// `limit` on a thread of its own.
fn answers_within<P: Send + 'static, A: Clone + Send + 'static>(paths: Vec<P>, limit: Duration, ask: impl Fn(&P) -> A + Send + 'static) -> Vec<A> {
    let found = Arc::new(Mutex::new(Vec::new()));
    let noted = Arc::clone(&found);
    finished_within(limit, |done| {
        let look = move || {
            for path in paths {
                let answer = ask(&path);
                noted.lock().unwrap_or_else(PoisonError::into_inner).push(answer);
            }
            let _ = done.send(());
        };
        let started = std::thread::Builder::new().name("path-look".to_owned()).spawn(look);
        started.map(|_| ()).map_err(|_| windows::core::Error::empty())
    });
    found.lock().unwrap_or_else(PoisonError::into_inner).clone()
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
    use super::{
        DriveKind, PathPresence, SeenFile, drive_kind, drop_missing_paths, is_dangerous_ending, is_network_path, keep_unless, look_at_files,
        look_within, not_found_code, probe_path, says_not_there,
    };
    use crate::config::scratch::ScratchDirectory;
    use std::path::{Path, PathBuf};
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
    fn a_look_says_what_is_there_how_large_and_touches_no_share() {
        let scratch = ScratchDirectory::new("file_look");
        let at = |name: &str| scratch.path.join(name);
        std::fs::write(at("%TEMP% a.txt"), "12345").unwrap();
        let share = PathBuf::from(r"\\server\share\a.txt");
        let paths = vec![at("%TEMP% a.txt"), scratch.path.clone(), at("gone.txt"), at(r"gone\b.txt"), share];
        let looks: Vec<_> = look_at_files(paths).into_iter().map(|(_, look)| (look.presence, look.bytes)).collect();
        use PathPresence::{Folder, Missing, Present, Unknown};
        assert_eq!(looks, [(Present, Some(5)), (Folder, None), (Missing, None), (Missing, None), (Unknown, None)]);
    }

    #[test]
    fn windows_says_which_endings_are_dangerous() {
        assert_eq!(["exe", "msu", "txt", "pdf", "png"].map(is_dangerous_ending), [true, true, false, false, false]);
    }

    #[test]
    fn a_path_is_there_by_its_whole_name_and_no_program_stands_in_for_it() {
        let scratch = ScratchDirectory::new("not_found_code");
        let at = |name: &str| scratch.path.join(name).to_string_lossy().into_owned();
        std::fs::write(at("tool.exe"), "").unwrap();
        std::fs::write(at("%TEMP%"), "").unwrap();
        assert_eq!((not_found_code(&at("tool")), not_found_code(&at("tool.exe"))), (Some(2), None));
        assert_eq!((not_found_code(&at("%TEMP%")), not_found_code(&at(r"gone\tool"))), (None, Some(3)));
        // Access denied, in use, a drive that is not ready.
        for code in [5, 32, 21] {
            assert!(!says_not_there(&std::io::Error::from_raw_os_error(code)), "{code}");
        }
    }

    #[test]
    fn a_file_that_does_not_answer_is_unknown_and_so_are_those_after_it() {
        let (release, held) = channel::<()>();
        let held = Mutex::new(held);
        let look = move |path: &Path| {
            if path == Path::new("2") {
                let _ = held.lock().unwrap().recv();
            }
            SeenFile { presence: PathPresence::Present, bytes: Some(1), written: None }
        };
        let found = look_within(["1", "2", "3"].map(PathBuf::from).to_vec(), Duration::from_secs(1), look);
        let presences: Vec<_> = found.iter().map(|(_, look)| look.presence).collect();
        assert_eq!(presences, [PathPresence::Present, PathPresence::Unknown, PathPresence::Unknown]);
        drop(release);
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
