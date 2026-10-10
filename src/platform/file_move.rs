//! Renaming a file without ever replacing another: std's rename replaces a
//! file already at the new name on Windows, so this asks Windows to move
//! the file only when the name is free, written through before it returns.

// -- Std Imports --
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
/// so a name that is not valid Unicode still names the same file.
fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MoveRefused, rename_keeping_others};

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
