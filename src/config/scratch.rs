//! A throwaway folder for tests that touch files: uniquely named under the
//! system temp directory and removed on drop, even when an assertion fails.

// -- Std Imports --
use std::path::PathBuf;

/// A uniquely named scratch directory. Tests run in parallel in one process, so
/// the name carries both the process id and the test name.
pub(crate) struct ScratchDirectory {
    pub(crate) path: PathBuf,
}

impl ScratchDirectory {
    pub(crate) fn new(test_name: &str) -> ScratchDirectory {
        let path = std::env::temp_dir().join(format!(
            "hexway-config-test-{}-{test_name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("scratch directory is creatable");
        ScratchDirectory { path }
    }

    pub(crate) fn write(&self, file_name: &str, bytes: &[u8]) -> PathBuf {
        let file_path = self.path.join(file_name);
        std::fs::write(&file_path, bytes).expect("scratch file is writable");
        file_path
    }
}

impl Drop for ScratchDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}
