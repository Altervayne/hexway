//! The lock of the one process that records the clipboard:
//! `%LOCALAPPDATA%\Hexboard\watcher.lock`, beside the store so moving the
//! store aside does not wait on it. It is a writer lock held for as long as
//! the process records; Windows frees it when the process ends.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use crate::config::write_lock::{LockRefused, WriteLock};

/// What `.lock` is added to.
const WATCHER_NAME: &str = "watcher";

/// The right to record, given up when it drops.
#[derive(Debug)]
pub struct WatcherLock {
    _lock: WriteLock,
}

impl WatcherLock {
    /// Take the lock beside the store folder `store`, or refuse at once when
    /// another process records.
    pub fn take(store: &Path) -> Result<WatcherLock, LockRefused> {
        WriteLock::take(&store.with_file_name(WATCHER_NAME)).map(|lock| WatcherLock { _lock: lock })
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::WatcherLock;
    use crate::config::scratch::ScratchDirectory;
    use crate::config::write_lock::{LockRefused, WriteLock};

    #[test]
    fn a_held_watcher_lock_refuses_a_second_watcher_and_not_a_writer() {
        let scratch = ScratchDirectory::new("hexboard_watcher_lock");
        let store = scratch.path.join("Hexboard").join("store");
        let first = WatcherLock::take(&store).expect("the first watcher");
        assert!(scratch.path.join("Hexboard").join("watcher.lock").exists());
        assert!(!store.exists());
        let other = store.clone();
        let refused = std::thread::spawn(move || matches!(WatcherLock::take(&other), Err(LockRefused::Held)));
        assert!(refused.join().unwrap());
        drop(WriteLock::take(&store).expect("a writer is free to write"));
        drop(first);
        drop(WatcherLock::take(&store).expect("free once the first ends"));
    }
}
