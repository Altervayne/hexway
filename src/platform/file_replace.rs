//! Replacing a file with another in one step: a finished partial file takes
//! the name of the file it replaces, written through before the call
//! returns, so the name always holds either the old file or the new one.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION};
use windows::Win32::Storage::FileSystem::{MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW};
use windows::core::{HRESULT, PCWSTR};

// -- Crate Imports --
use super::file_move::wide;

/// Why a file was not replaced. The file at the target name is left whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplaceRefused {
    /// One of the paths is not absolute, so it would depend on the current
    /// folder; nothing was asked of Windows.
    NotAbsolute,
    /// The target is open in another program that does not share it, or
    /// it is read-only.
    InUse,
    /// Windows refused, with the HRESULT its error came as.
    Failed { hresult: u32 },
}

impl std::fmt::Display for ReplaceRefused {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReplaceRefused::NotAbsolute => formatter.write_str("a path is not absolute"),
            ReplaceRefused::InUse => formatter.write_str("the file is in use or read-only"),
            ReplaceRefused::Failed { hresult } => write!(formatter, "Windows refused (HRESULT 0x{hresult:08X})"),
        }
    }
}

/// Move `from` to `to`, replacing the file named `to`. Both paths must be
/// absolute and on one volume; the move is a rename, never a copy.
pub fn replace_file(from: &Path, to: &Path) -> Result<(), ReplaceRefused> {
    if !from.is_absolute() || !to.is_absolute() {
        return Err(ReplaceRefused::NotAbsolute);
    }
    let (from, to) = (wide(from), wide(to));
    // SAFETY: both strings outlive the call, which copies them.
    let moved = unsafe {
        MoveFileExW(
            PCWSTR(from.as_ptr()),
            PCWSTR(to.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    moved.map_err(|error| {
        let in_use = [ERROR_SHARING_VIOLATION, ERROR_ACCESS_DENIED]
            .iter()
            .any(|code| error.code() == HRESULT::from_win32(code.0));
        if in_use { ReplaceRefused::InUse } else { ReplaceRefused::Failed { hresult: error.code().0 as u32 } }
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ReplaceRefused, replace_file};
    use crate::config::scratch::ScratchDirectory;

    #[test]
    fn a_relative_path_is_refused_before_windows_is_asked() {
        let scratch = ScratchDirectory::new("file_replace_relative");
        let target = scratch.write("shot.png", b"old");
        let refused = replace_file(std::path::Path::new("shot.hexsnap-partial"), &target);
        assert_eq!(refused, Err(ReplaceRefused::NotAbsolute));
        assert_eq!(std::fs::read(&target).expect("read"), b"old");
    }

    #[test]
    fn a_partial_replaces_the_target_and_is_gone() {
        let scratch = ScratchDirectory::new("file_replace_scratch");
        let target = scratch.write("shot.png", b"old");
        let partial = scratch.write("shot.hexsnap-partial", b"new");
        assert_eq!(replace_file(&partial, &target), Ok(()));
        assert_eq!(std::fs::read(&target).expect("read"), b"new");
        assert!(!partial.exists());
    }

    #[test]
    fn a_target_held_without_sharing_stays_whole() {
        use std::os::windows::fs::OpenOptionsExt;
        let scratch = ScratchDirectory::new("file_replace_held");
        let target = scratch.write("shot.png", b"old");
        let partial = scratch.write("shot.hexsnap-partial", b"new");
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&target).expect("held");
        assert_eq!(replace_file(&partial, &target), Err(ReplaceRefused::InUse));
        drop(held);
        assert_eq!(std::fs::read(&target).expect("read"), b"old");
        assert!(partial.exists());
    }

    /// Replaces a file in a folder the tester names, such as a second drive,
    /// a USB stick or a network share, where scratch folders never go. Run
    /// from Git Bash with
    /// `HEXWAY_REPLACE_FOLDER=D:/replace-check cargo test a_file_is_replaced_in_a_chosen_folder -- --ignored`;
    /// the folder must exist and is left as it was found.
    #[test]
    #[ignore = "writes in a folder outside the scratch area"]
    fn a_file_is_replaced_in_a_chosen_folder() {
        let folder = std::env::var_os("HEXWAY_REPLACE_FOLDER").expect("HEXWAY_REPLACE_FOLDER names a folder");
        let folder = std::path::absolute(std::path::PathBuf::from(folder)).expect("an absolute folder");
        let target = folder.join("hexway-replace-check.png");
        let partial = folder.join("hexway-replace-check.hexsnap-partial");
        std::fs::write(&target, b"old").expect("target written");
        std::fs::write(&partial, b"new").expect("partial written");
        let replaced = replace_file(&partial, &target);
        let read = std::fs::read(&target);
        let _ = std::fs::remove_file(&target);
        let _ = std::fs::remove_file(&partial);
        assert_eq!(replaced, Ok(()));
        assert_eq!(read.expect("read"), b"new");
    }
}
