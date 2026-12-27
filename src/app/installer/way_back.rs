//! The version from before an update, kept beside the new one until that has
//! proved it runs: its programs in `.previous`, with a copy of the record they
//! were installed with. The two together, whole, are a version Setup can put
//! back, in the same run or a later one; a new version that never started is
//! so not taken for an install left half done. No run takes a kept version
//! away: it goes once the new one proved itself, once it is back in place, or
//! with the uninstall. It goes back through second names of its files, so a
//! try that stops part way leaves it whole for the next.

// -- Std Imports --
use std::io::ErrorKind;
use std::path::Path;

// -- Crate Imports --
use super::facts::{INCOMING, PREVIOUS};
use super::staging::file_names;
use super::staging_error::{StagingCause, StagingError, remove_with_retries, rename_with_retries};
use super::steps::SwapFailure;
use crate::app::install_folder::KEPT_RECORD_NAME;
use crate::app::uninstall::is_link;
use crate::config::{HEXWAY_PROGRAM, InstallRecord, InstallRecordRead, ProgramRecord, load_install_record};
use crate::sha256::sha256_hex;

/// A version that can be put back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct WayBack {
    pub(super) record: InstallRecord,
    /// The record's own bytes, to put back as they were.
    pub(super) bytes: Vec<u8>,
}

impl WayBack {
    /// The version kept in `folder`, whole enough to go back: its record is
    /// read, and its Hexway is the one that record names.
    pub(super) fn kept_in(folder: &Path) -> Option<WayBack> {
        let previous = folder.join(PREVIOUS);
        if std::fs::symlink_metadata(&previous).map_or(true, |metadata| is_link(&metadata)) {
            return None;
        }
        let path = previous.join(KEPT_RECORD_NAME);
        let InstallRecordRead::Here { record, .. } = load_install_record(&path) else {
            return None;
        };
        let bytes = std::fs::read(&path).ok()?;
        let program = std::fs::read(previous.join(HEXWAY_PROGRAM)).ok()?;
        let whole = !record.version.is_empty() && !record.interrupted();
        let kept = WayBack { record, bytes };
        (whole && kept.hexway()?.sha256 == sha256_hex(&program)).then_some(kept)
    }

    /// The version kept in `folder` when Setup offers it: the install there,
    /// which `current` describes, is finished and holds another Hexway.
    pub(super) fn offered(folder: &Path, current: Option<&InstallRecord>) -> Option<WayBack> {
        let current = current.filter(|current| !current.interrupted())?;
        let kept = WayBack::kept_in(folder)?;
        (hexway_in(current).map(|now| &now.sha256) != kept.hexway().map(|then| &then.sha256)).then_some(kept)
    }

    fn hexway(&self) -> Option<&ProgramRecord> {
        hexway_in(&self.record)
    }

    /// The `settings.ini` schema the kept Hexway writes.
    pub(super) fn settings_schema(&self) -> u32 {
        self.hexway().map_or(1, |hexway| hexway.settings_schema)
    }

    /// Put each program kept in `folder` over the installed one, then take
    /// away those `now` lists that this version never had.
    pub(super) fn put_programs_back(&self, folder: &Path, now: Option<&InstallRecord>) -> Result<(), String> {
        let (previous, incoming) = (folder.join(PREVIOUS), folder.join(INCOMING));
        if std::fs::symlink_metadata(&incoming).is_ok_and(|metadata| is_link(&metadata)) {
            return Err(StagingError::new(SwapFailure::Other, StagingCause::Linked).to_string());
        }
        std::fs::create_dir_all(&incoming).map_err(|error| error.to_string())?;
        for name in file_names().filter(|name| previous.join(name).exists()) {
            let staged = incoming.join(name);
            match std::fs::remove_file(&staged) {
                Err(error) if error.kind() != ErrorKind::NotFound => return Err(format!("{name}: {error}")),
                _ => {}
            }
            std::fs::hard_link(previous.join(name), &staged).map_err(|error| format!("{name}: {error}"))?;
            rename_with_retries(&staged, &folder.join(name)).map_err(|error| format!("{name}: {error}"))?;
        }
        let added = |name: &&str| now.is_some_and(|now| lists(now, name)) && !lists(&self.record, name);
        for name in file_names().filter(added).filter(|name| folder.join(name).exists()) {
            remove_with_retries(&folder.join(name)).map_err(|error| format!("{name}: {error}"))?;
        }
        Ok(())
    }
}

/// Keep `bytes`, the record of the version just moved to `.previous` in
/// `folder`, beside its programs.
pub(super) fn keep_record(folder: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(folder.join(PREVIOUS).join(KEPT_RECORD_NAME), bytes).map_err(|error| error.to_string())
}

/// Hexway's own section of `record`.
pub(super) fn hexway_in(record: &InstallRecord) -> Option<&ProgramRecord> {
    record.programs.iter().find(|program| program.token == "hexway")
}

fn lists(record: &InstallRecord, name: &str) -> bool {
    record.programs.iter().any(|program| program.files.iter().any(|file| file.eq_ignore_ascii_case(name)))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PREVIOUS, WayBack, keep_record};
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::config::{InstallRecord, ProgramRecord, save_install_record};
    use crate::sha256::sha256_hex;

    fn record(version: &str, program: &[u8], files: &[&str]) -> InstallRecord {
        let hexway = ProgramRecord {
            token: "hexway".to_owned(),
            sha256: sha256_hex(program),
            files: files.iter().map(|file| (*file).to_owned()).collect(),
            ..ProgramRecord::default()
        };
        InstallRecord { version: version.to_owned(), programs: vec![hexway], ..InstallRecord::default() }
    }

    /// 1.1.0 with Hexpick in place, 1.0.0 kept beside it.
    fn updated(name: &str) -> (ScratchFolder, InstallRecord) {
        let scratch = ScratchFolder::new(name);
        std::fs::create_dir(scratch.path.join(PREVIOUS)).expect("scratch");
        for (file, bytes) in [("hexway.exe", &b"new"[..]), ("hexpick.exe", b"pick"), (".previous/hexway.exe", b"old")] {
            std::fs::write(scratch.path.join(file), bytes).expect("scratch");
        }
        let source = scratch.path.join("record.ini");
        save_install_record(&source, &record("1.0.0", b"old", &["hexway.exe"])).expect("scratch");
        keep_record(&scratch.path, &std::fs::read(&source).expect("scratch")).expect("kept");
        (scratch, record("1.1.0", b"new", &["hexway.exe", "hexpick.exe"]))
    }

    #[test]
    fn a_kept_version_is_offered_whole_over_a_finished_install_of_another_alone() {
        let (scratch, now) = updated("way_back_offered");
        let offered = |current: &InstallRecord| WayBack::offered(&scratch.path, Some(current)).map(|kept| kept.record.version);
        assert_eq!(offered(&now).as_deref(), Some("1.0.0"));
        assert_eq!(offered(&InstallRecord { installing: Some("1.1.0".to_owned()), ..now.clone() }), None, "under way");
        assert_eq!(offered(&record("1.0.0", b"old", &[])), None, "it is back already");
        std::fs::write(scratch.path.join(".previous/hexway.exe"), b"ol").expect("scratch");
        assert_eq!(WayBack::kept_in(&scratch.path), None, "cut short");
    }

    #[test]
    fn a_putting_back_that_stops_part_way_leaves_the_kept_version_whole_and_the_next_try_ends_it() {
        use std::os::windows::fs::OpenOptionsExt;
        let (scratch, now) = updated("way_back_again");
        let kept = WayBack::kept_in(&scratch.path).expect("whole");
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(scratch.path.join("hexpick.exe")).expect("held");
        assert!(kept.put_programs_back(&scratch.path, Some(&now)).is_err(), "Hexpick cannot go");
        drop(held);
        assert_eq!(WayBack::kept_in(&scratch.path), Some(kept.clone()), "still whole");
        kept.put_programs_back(&scratch.path, Some(&now)).expect("the next try lands");
        assert_eq!(std::fs::read(scratch.path.join("hexway.exe")).expect("back"), b"old");
        assert!(!scratch.path.join("hexpick.exe").exists(), "1.0.0 had none");
    }
}
