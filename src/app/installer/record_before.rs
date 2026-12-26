//! `install.ini` as a run found it, for the undo that puts it back byte for
//! byte.

// -- Std Imports --
use std::io::ErrorKind;
use std::path::Path;

/// The bytes of the record at `path`, or none when there is no file. One that
/// is there and cannot be read is an error: taken for none, the undo would
/// delete it.
pub(super) fn record_bytes(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

/// Put the record at `path` back as `before`.
pub(super) fn put_back(path: &Path, before: Option<Vec<u8>>) -> std::io::Result<()> {
    match before {
        Some(bytes) => std::fs::write(path, bytes),
        None => std::fs::remove_file(path),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{put_back, record_bytes};
    use crate::app::uninstall::scratch_harness::ScratchFolder;

    #[test]
    fn a_record_comes_back_byte_for_byte_and_one_that_cannot_be_read_is_no_absent_one() {
        let scratch = ScratchFolder::new("record_before");
        let path = scratch.path.join("install.ini");
        assert_eq!(record_bytes(&path), Ok(None));
        std::fs::write(&path, b"[install]\n; mine \xe9\n").expect("scratch");
        let before = record_bytes(&path).expect("read");
        std::fs::write(&path, b"another").expect("scratch");
        put_back(&path, before).expect("put back");
        assert_eq!(std::fs::read(&path).expect("read"), b"[install]\n; mine \xe9\n");
        put_back(&path, None).expect("none before");
        assert!(!path.exists());
        std::fs::create_dir(&path).expect("scratch");
        assert!(record_bytes(&path).is_err(), "there, and not a file that reads");
    }
}
