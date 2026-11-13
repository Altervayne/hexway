//! Renaming a file without ever replacing another: std's rename replaces a
//! file already at the new name on Windows, so this asks Windows to move
//! the file only when the name is free, written through before it returns.

// -- Std Imports --
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS};
use windows::Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW};
use windows::core::{HRESULT, PCWSTR};

/// Why a file was not renamed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveRefused {
    /// A file already has the new name; it is left as it is.
    NameTaken,
    /// Windows refused, with its error code: the file open elsewhere,
    /// read-only, or gone.
    Failed(u32),
}

impl std::fmt::Display for MoveRefused {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MoveRefused::NameTaken => formatter.write_str("a file already has that name"),
            MoveRefused::Failed(code) => {
                write!(formatter, "Windows refused (hresult 0x{code:08X})")
            }
        }
    }
}

/// A null-terminated UTF-16 copy of `path`, every unit as Windows holds it,
/// so a name that is not valid Unicode still names the same file. A long
/// drive or network path gets the verbatim prefix, as std gives it when it
/// opens a file, since the plain form stops working near 260 units.
pub(super) fn wide(path: &Path) -> Vec<u16> {
    let mut units: Vec<u16> = path.as_os_str().encode_wide().collect();
    if units.len() >= LONG_PATH_UNITS {
        units = verbatim(units);
    }
    units.push(0);
    units
}

/// Paths this long or longer are converted by `verbatim`.
const LONG_PATH_UNITS: usize = 240;

/// `units` in the verbatim form when it is a drive or network path that is
/// not in it yet, forward slashes made backslashes; any other path as it is.
fn verbatim(units: Vec<u16>) -> Vec<u16> {
    let text = |value: &str| value.encode_utf16().collect::<Vec<u16>>();
    let (backslash, slash, colon) = (u16::from(b'\\'), u16::from(b'/'), u16::from(b':'));
    let (prefix, rest) = if units.starts_with(&text(r"\\?\")) {
        return units;
    } else if units.starts_with(&text(r"\\")) {
        (text(r"\\?\UNC\"), &units[2..])
    } else if units.len() > 2 && units[1] == colon && units[2] == backslash {
        (text(r"\\?\"), &units[..])
    } else {
        return units;
    };
    let mut long = prefix;
    long.extend(rest.iter().map(|unit| if *unit == slash { backslash } else { *unit }));
    long
}

/// Rename `from` to `to`, only while no file is named `to`.
pub fn rename_keeping_others(from: &Path, to: &Path) -> Result<(), MoveRefused> {
    let (from, to) = (wide(from), wide(to));
    // SAFETY: both strings outlive the call, which copies them.
    let moved = unsafe {
        MoveFileExW(
            PCWSTR(from.as_ptr()),
            PCWSTR(to.as_ptr()),
            MOVEFILE_WRITE_THROUGH,
        )
    };
    moved.map_err(|error| {
        let taken = [ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS]
            .iter()
            .any(|code| error.code() == HRESULT::from_win32(code.0));
        if taken {
            MoveRefused::NameTaken
        } else {
            MoveRefused::Failed(error.code().0 as u32)
        }
    })
}

/// `rename_keeping_others` as an `io` result, for the moves `config` is
/// handed: a taken name reads as `AlreadyExists`.
pub fn rename_never_replacing(from: &Path, to: &Path) -> io::Result<()> {
    rename_keeping_others(from, to).map_err(|refused| match refused {
        MoveRefused::NameTaken => io::Error::from(io::ErrorKind::AlreadyExists),
        MoveRefused::Failed(_) => io::Error::other(refused.to_string()),
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MoveRefused, rename_keeping_others, verbatim};

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn a_long_path_takes_the_verbatim_form_and_others_stay() {
        assert_eq!(verbatim(units(r"C:\a/b")), units(r"\\?\C:\a\b"));
        assert_eq!(verbatim(units(r"\\server\share\x")), units(r"\\?\UNC\server\share\x"));
        assert_eq!(verbatim(units(r"\\?\C:\a")), units(r"\\?\C:\a"));
        assert_eq!(verbatim(units(r"relative\x")), units(r"relative\x"));
    }

    #[test]
    fn a_file_in_a_very_long_folder_is_renamed_without_replacing() {
        let scratch = crate::config::scratch::ScratchDirectory::new("file_move_long");
        let mut folder = std::path::PathBuf::from(format!(r"\\?\{}", scratch.path.display()));
        while folder.as_os_str().len() < 300 {
            folder.push("a-long-folder-name-for-the-test");
        }
        std::fs::create_dir_all(&folder).expect("a long folder");
        let from = folder.join("part.hexsnap-partial");
        let to = folder.join("done.png");
        std::fs::write(&from, b"x").expect("written");
        // Without the verbatim prefix these paths are over the old limit.
        let plain = |path: &std::path::Path| path.to_string_lossy().trim_start_matches(r"\\?\").to_owned();
        assert!(plain(&to).len() > 260);
        let moved = rename_keeping_others(std::path::Path::new(&plain(&from)), std::path::Path::new(&plain(&to)));
        assert_eq!(moved, Ok(()));
        assert!(to.exists() && !from.exists());
    }

    #[test]
    fn a_rename_never_replaces_a_file_and_a_free_name_takes_it() {
        let folder = std::env::temp_dir().join(format!("hexway-file-move-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a scratch folder");
        let from = folder.join("config.ini");
        let taken = folder.join("config.before-handover.ini");
        std::fs::write(&from, b"[look]\n").expect("written");
        std::fs::write(&taken, b"kept").expect("written");
        assert_eq!(
            rename_keeping_others(&from, &taken),
            Err(MoveRefused::NameTaken)
        );
        assert_eq!(std::fs::read(&taken).expect("read"), b"kept");
        let free = folder.join("config.before-handover-2.ini");
        assert_eq!(rename_keeping_others(&from, &free), Ok(()));
        assert!(!from.exists());
        assert_eq!(std::fs::read(&free).expect("read"), b"[look]\n");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
