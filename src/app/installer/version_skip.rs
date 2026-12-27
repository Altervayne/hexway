//! A version an update put back is not offered again by itself: `update.ini`
//! remembers it. The Hexway just put back may hold that file as it starts, so
//! the write is tried again for a moment; one that never lands is only said in
//! the report, and never undoes the putting back.

// -- Std Imports --
use std::path::Path;
use std::time::Duration;

// -- Crate Imports --
use crate::config::{UpdateVersion, default_update_record_path, skip_update_version};

/// How long another writer is waited for, try by try.
const PAUSES: [Duration; 8] = [Duration::from_millis(250); 8];

/// Remember that `version` is not to be offered again.
pub(super) fn skip_version(version: &str) -> Result<(), String> {
    let path = default_update_record_path().ok_or("Windows names no folder for update.ini")?;
    skip_at(&path, version, std::thread::sleep)
}

fn skip_at(path: &Path, version: &str, pause: impl Fn(Duration)) -> Result<(), String> {
    let version = UpdateVersion::parse(version).ok_or_else(|| format!("{version} is no version"))?;
    let mut pauses = PAUSES.iter();
    loop {
        match (skip_update_version(path, version), pauses.next()) {
            (Err(_), Some(wait)) => pause(*wait),
            (outcome, _) => return outcome,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PAUSES, skip_at};
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::config::{UpdateVersion, load_update_record};
    use std::cell::Cell;

    #[test]
    fn a_skip_the_file_refuses_is_tried_again_for_a_moment_and_then_only_said() {
        let scratch = ScratchFolder::new("version_skip");
        let path = scratch.path.join("update.ini");
        skip_at(&path, "1.4.1", |_| panic!("no wait")).expect("noted");
        assert_eq!(load_update_record(Some(&path)).skipped, UpdateVersion::parse("1.4.1"));
        // A folder in the file's place is never written over.
        let blocked = scratch.path.join("blocked.ini");
        std::fs::create_dir(&blocked).expect("scratch");
        let waits = Cell::new(0);
        assert!(skip_at(&blocked, "1.4.1", |_| waits.set(waits.get() + 1)).is_err());
        assert_eq!(waits.get(), PAUSES.len());
        assert!(skip_at(&path, "nightly", |_| ()).is_err());
    }
}
