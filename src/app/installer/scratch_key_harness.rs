//! A scratch Installed apps key for the system run tests, never the real one.

// -- Crate Imports --
use crate::platform::remove_apps_entry;

/// Keys no one else uses.
pub(super) const SCRATCH_ROOT: &str = r"Software\HexwayTestScratchSetupRun";

/// A scratch Installed apps key under the current user's hive, its root
/// removed when the test begins and again when it ends, even when an
/// assertion fails.
pub(super) struct ScratchKey(pub(super) String);

impl ScratchKey {
    pub(super) fn new(key: &str) -> ScratchKey {
        assert!(Self::root_of(key).starts_with(SCRATCH_ROOT), "{key} is not under a scratch root");
        let _ = remove_apps_entry(Self::root_of(key));
        ScratchKey(key.to_owned())
    }

    /// The scratch root above `key`, the whole of what a test writes.
    fn root_of(key: &str) -> &str {
        key.rsplit_once('\\').map_or(key, |(root, _)| root)
    }
}

impl Drop for ScratchKey {
    fn drop(&mut self) {
        let _ = remove_apps_entry(Self::root_of(&self.0));
    }
}
