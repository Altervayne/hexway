//! Throwaway folders for the uninstaller's tests, uniquely named under the
//! system temp folder and removed on drop, even when an assertion fails.
//! Each junction a test makes is unlinked first, so the removal never walks
//! into what it points at.

// -- Std Imports --
use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// A scratch folder and the junctions made in it.
pub(in crate::app) struct ScratchFolder {
    pub(in crate::app) path: PathBuf,
    junctions: RefCell<Vec<PathBuf>>,
}

impl ScratchFolder {
    pub(in crate::app) fn new(test_name: &str) -> ScratchFolder {
        let path = std::env::temp_dir().join(format!("hexway-uninstall-test-{}-{test_name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("scratch folder");
        ScratchFolder { path, junctions: RefCell::new(Vec::new()) }
    }

    /// Make `link` a junction to `target`, as `mklink /J` does.
    pub(in crate::app) fn junction(&self, link: &Path, target: &Path) {
        let made = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .stdout(std::process::Stdio::null())
            .status()
            .expect("cmd runs");
        assert!(made.success(), "junction {}", link.display());
        self.junctions.borrow_mut().push(link.to_path_buf());
    }
}

impl Drop for ScratchFolder {
    fn drop(&mut self) {
        for link in self.junctions.borrow().iter() {
            let _ = std::fs::remove_dir(link);
        }
        let _ = std::fs::remove_dir_all(&self.path);
    }
}
