//! A downloaded Setup held open while it is checked and until it has started.
//! The handle reads and shares only reading, so Windows still starts the file,
//! and refuses to write, rename or delete it, or to rename its folder. Its path
//! is the one Windows has for that handle, never the one it was opened by: a
//! link put on the way meanwhile leads nowhere else.

// -- Std Imports --
use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

// -- Windows Imports --
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Security::Cryptography::{
    BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData,
};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ};

// -- Crate Imports --
use crate::platform::file_identity::final_path_of;

const PIECE_BYTES: usize = 64 * 1024;

/// Why a file is not the Setup a release names. A number is Windows' error
/// code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldRefused {
    /// It cannot be opened or read, or another program holds it for writing.
    Unreadable(u32),
    /// A folder or a link.
    NotAFile,
    /// It is not in the folder it should be in: a link led out of it.
    Elsewhere,
    WrongSize,
    WrongHash,
}

/// The very file a release names. It cannot change while this lives: keep it
/// until Setup has started.
#[derive(Debug)]
pub struct HeldSetup {
    path: PathBuf,
    _held: File,
}

impl HeldSetup {
    /// Hold the file at `path` and check it through the same handle. It must
    /// sit directly in `folder`, a path with no link on the way
    /// (`final_path_at`).
    pub fn check(path: &Path, folder: &Path, size: u64, sha256: &[u8; 32]) -> Result<HeldSetup, HoldRefused> {
        let unreadable = |error: io::Error| HoldRefused::Unreadable(error.raw_os_error().map_or(0, |code| code as u32));
        let mut held = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ.0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(path)
            .map_err(unreadable)?;
        let metadata = held.metadata().map_err(unreadable)?;
        if !metadata.is_file() {
            return Err(HoldRefused::NotAFile);
        }
        // SAFETY: the file is open.
        let place = unsafe { final_path_of(HANDLE(held.as_raw_handle())) };
        let place = place.map_err(|code| HoldRefused::Unreadable(code.0 as u32 & 0xFFFF))?;
        if place.parent() != Some(folder) {
            return Err(HoldRefused::Elsewhere);
        }
        if metadata.len() != size {
            return Err(HoldRefused::WrongSize);
        }
        if hash_of(&mut held).map_err(unreadable)? != *sha256 {
            return Err(HoldRefused::WrongHash);
        }
        Ok(HeldSetup { path: place, _held: held })
    }

    /// Where the held file is.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// The SHA-256 of what `file` holds from here to its end, a piece at a time.
fn hash_of(file: &mut File) -> io::Result<[u8; 32]> {
    let hash = RunningHash::start()?;
    let mut piece = vec![0; PIECE_BYTES];
    loop {
        let count = file.read(&mut piece)?;
        if count == 0 {
            return hash.finish();
        }
        hash.add(&piece[..count])?;
    }
}

/// A SHA-256 BCrypt is working out, destroyed on drop.
struct RunningHash(BCRYPT_HASH_HANDLE);

impl RunningHash {
    fn start() -> io::Result<RunningHash> {
        let mut handle = BCRYPT_HASH_HANDLE::default();
        // SAFETY: the algorithm is a constant pseudo handle, and BCrypt
        // allocates the hash object itself.
        let status = unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut handle, None, None, 0) };
        status.ok()?;
        Ok(RunningHash(handle))
    }

    fn add(&self, bytes: &[u8]) -> io::Result<()> {
        // SAFETY: the hash is open and the call only reads the slice.
        Ok(unsafe { BCryptHashData(self.0, bytes, 0) }.ok()?)
    }

    fn finish(self) -> io::Result<[u8; 32]> {
        let mut digest = [0; 32];
        // SAFETY: the hash is open and the buffer has the digest's size.
        unsafe { BCryptFinishHash(self.0, &mut digest, 0) }.ok()?;
        Ok(digest)
    }
}

impl Drop for RunningHash {
    fn drop(&mut self) {
        // SAFETY: the handle `start` made, destroyed once.
        let _ = unsafe { BCryptDestroyHash(self.0) };
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HeldSetup, HoldRefused, PIECE_BYTES};
    use crate::config::scratch::ScratchDirectory;
    use crate::platform::final_path_at;
    use crate::sha256::sha256;

    #[test]
    fn the_named_file_is_held_and_nothing_can_change_it_until_it_is_let_go() {
        let scratch = ScratchDirectory::new("held_setup");
        std::fs::create_dir(scratch.path.join("update")).unwrap();
        let bytes: Vec<u8> = (0..2 * PIECE_BYTES + 5).map(|index| (index % 253) as u8).collect();
        let path = scratch.write("update/setup.exe", &bytes);
        let folder = final_path_at(&scratch.path.join("update")).unwrap();
        let held = HeldSetup::check(&path, &folder, bytes.len() as u64, &sha256(&bytes)).expect("held");
        assert_eq!(held.path(), folder.join("setup.exe"));
        assert!(std::fs::read(&path).is_ok_and(|read| read == bytes), "reading is shared");
        assert!(std::fs::OpenOptions::new().write(true).open(&path).is_err());
        assert!(std::fs::rename(&path, scratch.path.join("other.exe")).is_err());
        assert!(std::fs::rename(scratch.path.join("update"), scratch.path.join("moved")).is_err());
        assert!(std::fs::remove_file(&path).is_err());
        drop(held);
        std::fs::remove_file(&path).expect("let go");
    }

    #[test]
    fn a_file_of_another_size_or_hash_or_held_for_writing_is_refused() {
        let scratch = ScratchDirectory::new("held_setup_refused");
        let path = scratch.write("setup.exe", b"setup");
        let folder = final_path_at(&scratch.path).unwrap();
        let hash = sha256(b"setup");
        let refused = |size, hash: &[u8; 32]| HeldSetup::check(&path, &folder, size, hash).unwrap_err();
        assert_eq!(refused(4, &hash), HoldRefused::WrongSize);
        assert_eq!(refused(6, &hash), HoldRefused::WrongSize);
        assert_eq!(refused(5, &sha256(b"setuq")), HoldRefused::WrongHash);
        let writer = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        assert!(matches!(refused(5, &hash), HoldRefused::Unreadable(_)));
        drop(writer);
        assert!(HeldSetup::check(&path, &folder, 5, &hash).is_ok());
        assert!(matches!(
            HeldSetup::check(&scratch.path.join("gone.exe"), &folder, 5, &hash),
            Err(HoldRefused::Unreadable(2))
        ));
        assert!(HeldSetup::check(&scratch.path, &folder, 5, &hash).is_err(), "a folder");
    }
}
