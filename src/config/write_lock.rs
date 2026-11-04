//! The writer lock for a file two programs may save: `<file>.lock` beside it,
//! opened with no sharing, so a second writer, in this process or another,
//! cannot open it while the first holds it. A save takes it on the thread
//! that writes, just before it compares the bytes on disk with the ones it
//! last read, and drops it right after the rename, so the lock is held across
//! that one window and never longer. Windows closes the handle when a process
//! ends, so a crash leaves no stale lock. The lock file stays empty and is
//! never read; deleting it is harmless.

// -- Std Imports --
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

// What opening a file another handle holds unshared fails with.
const ERROR_SHARING_VIOLATION: i32 = 32;

/// A held writer lock, freed when it drops.
#[derive(Debug)]
pub(in crate::config) struct WriteLock {
    _file: File,
}

/// Why a writer could not take the lock. Nothing was read or written.
#[derive(Debug)]
pub enum LockRefused {
    /// Another writer holds it.
    Held,
    /// The lock file could not be created or opened.
    Failed(io::Error),
}

impl LockRefused {
    /// Whether another writer holds the lock: a save worth trying again.
    pub fn is_held(&self) -> bool {
        matches!(self, LockRefused::Held)
    }
}

impl std::fmt::Display for LockRefused {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LockRefused::Held => formatter.write_str("another writer holds the file"),
            LockRefused::Failed(error) => write!(formatter, "the writer lock could not be taken: {error}"),
        }
    }
}

impl WriteLock {
    /// Take the lock for `file`, creating its folder when it has none yet,
    /// or refuse at once when another writer holds it.
    pub(in crate::config) fn take(file: &Path) -> Result<WriteLock, LockRefused> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(LockRefused::Failed)?;
        }
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(lock_path(file))
            .map(|file| WriteLock { _file: file })
            .map_err(|error| match error.raw_os_error() {
                Some(ERROR_SHARING_VIOLATION) => LockRefused::Held,
                _ => LockRefused::Failed(error),
            })
    }
}

/// The lock file of `file`: its full name with `.lock` added.
pub(in crate::config) fn lock_path(file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".lock");
    PathBuf::from(name)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LockRefused, WriteLock, lock_path};
    use crate::config::scratch::ScratchDirectory;

    #[test]
    fn a_held_lock_refuses_a_second_writer_and_frees_when_its_handle_drops() {
        let scratch = ScratchDirectory::new("write_lock_held");
        let file = scratch.path.join("Hexpick").join("settings.ini");
        let first = WriteLock::take(&file).expect("the first writer takes it");
        assert!(lock_path(&file).exists());
        assert!(matches!(WriteLock::take(&file), Err(LockRefused::Held)));
        // A second thread is a second writer too.
        let other = file.clone();
        let refused = std::thread::spawn(move || matches!(WriteLock::take(&other), Err(LockRefused::Held)));
        assert!(refused.join().expect("the thread ends"));
        drop(first);
        let second = WriteLock::take(&file).expect("free once the first drops");
        drop(second);
        assert!(!file.exists(), "the lock never creates the file it guards");
        let failed = LockRefused::Failed(std::io::Error::other("no disk")).to_string();
        assert_eq!(failed, "the writer lock could not be taken: no disk");
    }

    #[test]
    fn the_lock_file_sits_beside_its_file() {
        let scratch = ScratchDirectory::new("write_lock_path");
        let file = scratch.path.join("history.ini");
        assert_eq!(lock_path(&file), scratch.path.join("history.ini.lock"));
    }
}
