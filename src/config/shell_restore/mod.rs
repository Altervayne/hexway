//! `%LOCALAPPDATA%\Hexway\shell-restore.ini`: how Windows' taskbar was before
//! Hexway changed it, written and read back before any change, so whatever
//! ends Hexway, it or its next start can put it back. It holds
//! one auto-hide value, the one Hexway found (`taskbar_state_before`) and the
//! one it set (`taskbar_state_applied`), the holding process by its id and
//! start time, and how the last hold ended. Its own file, apart from
//! `state.ini`: losing the choice is safe, losing this is not, and neither
//! failure takes the other with it. Never roams, keeps no save point, and
//! holds no heartbeat: it changes only when a hold begins or ends. A hold
//! whose give-back could not be checked stays held and keeps how it ended
//! (`intended_end`), for whoever settles it.
//!
//! Reading is strict. A held record must read whole from `installation` to
//! `taskbar_state_applied`, or it is damaged: its original is unknown and no
//! Windows setting is changed from it. A held record of another installation
//! is foreign. A held record of a newer schema still restores from its
//! frozen keys. Keys this version does not know are kept by every write.

// Submodules.
mod record_read;
#[cfg(test)]
mod restore_file_tests;

pub use record_read::{Hold, LastEnd, RecordRead, RestoreRecord};

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use record_read::{INTENDED_END, intended_end_text};
use super::settings::{SaveOutcome, SettingsPaths, StoreOperation, read_settings_bytes, save_without_save_points};
use super::state_file::{format_instant, snapshot_with};

const RESTORE_FILE_NAME: &str = "shell-restore.ini";
const SECTION_RESTORE: &str = "restore";
const HEADER: &str = "; Hexway puts Windows' taskbar back from this file if it ends without doing so itself.";
/// The schema this version writes.
pub const RESTORE_SCHEMA: u32 = 1;

/// `%LOCALAPPDATA%\Hexway\shell-restore.ini`.
pub fn default_restore_path() -> Option<PathBuf> {
    Some(super::hexway_folder("LOCALAPPDATA")?.join(RESTORE_FILE_NAME))
}

/// Why a write did not land.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordWriteError {
    /// Another writer changed the file since it was last read: read it again
    /// and decide again.
    ChangedOnDisk,
    Failed(String),
}

/// Why a record is set aside, as its new name says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetAside {
    Damaged,
    Foreign,
}

/// The record on disk and the bytes this process last read or wrote of it,
/// so a write over another writer's change is refused, never lost.
pub struct RestoreFile {
    path: PathBuf,
    /// `None` until read; `Some(None)` when there was no file.
    baseline: Option<Option<Vec<u8>>>,
    /// The last read was of a newer schema: writes leave `schema` as it is.
    newer: bool,
    /// When the last unclean end was found, as the last read said.
    last_unclean: Option<i64>,
}

impl RestoreFile {
    pub fn new(path: PathBuf) -> RestoreFile {
        RestoreFile { path, baseline: None, newer: false, last_unclean: None }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Read the record for the installation `installation`, taking what was
    /// read as the baseline of the next write.
    pub fn read(&mut self, installation: &str) -> RecordRead {
        let bytes = read_settings_bytes(&self.path);
        let read = match &bytes {
            Ok(None) => RecordRead::Absent,
            Ok(Some(bytes)) => record_read::read_record(bytes, installation),
            Err(_) => RecordRead::Damaged,
        };
        self.newer = matches!(read, RecordRead::Newer(_));
        self.last_unclean = match read {
            RecordRead::Here(record) => record.unclean_at,
            _ => None,
        };
        self.baseline = Some(bytes.unwrap_or(None));
        read
    }

    /// Write a hold for `installation` and read it back: `held = yes`, what
    /// to put back, who holds it, and a clean last end, since only the
    /// person's own act or a clean start takes over.
    pub fn write_hold(&mut self, installation: &str, hold: &Hold) -> Result<(), RecordWriteError> {
        let mut operations = vec![
            set("schema", RESTORE_SCHEMA.to_string()),
            set("installation", installation.to_owned()),
            set("held", "yes".to_owned()),
            set("owner_pid", hold.owner_id.to_string()),
            set("owner_started", hold.owner_started.to_string()),
            set("taskbar_state_before", hold.before.to_string()),
            set("taskbar_state_applied", hold.applied.to_string()),
            set("last_end", LastEnd::Clean.token().to_owned()),
        ];
        operations.extend(format_instant(hold.taken_at).map(|stamp| set("taken_at", stamp)));
        operations.push(remove(INTENDED_END));
        self.write(&operations)
    }

    /// Write that the hold in the record ended as `end`, its give-back not
    /// checked yet; it stays held. A record with no hold of this version's
    /// is left as it is.
    pub fn write_intended_end(&mut self, installation: &str, end: LastEnd) -> Result<(), RecordWriteError> {
        match self.read(installation) {
            RecordRead::Here(RestoreRecord { hold: Some(hold), intended_end, .. }) if intended_end != Some(end) => {
                self.write(&[set(INTENDED_END, intended_end_text(end, hold.owner_started))])
            }
            _ => Ok(()),
        }
    }

    /// Write the hold released: `held = no`, how it ended, and, for an end
    /// that was not clean, when it was found at `found_at`, the one the last
    /// read found kept beside it. What was put back and who held it go, so a
    /// stale original is never there for a later take.
    pub fn write_release(&mut self, installation: &str, end: LastEnd, found_at: i64) -> Result<(), RecordWriteError> {
        let earlier = self.last_unclean;
        let mut operations = Vec::new();
        if !self.newer {
            operations.push(set("schema", RESTORE_SCHEMA.to_string()));
            operations.push(set("installation", installation.to_owned()));
        }
        operations.push(set("held", "no".to_owned()));
        operations.push(set("last_end", end.token().to_owned()));
        if end != LastEnd::Clean {
            operations.extend(format_instant(found_at).map(|stamp| set("unclean_at", stamp)));
            match earlier.filter(|earlier| *earlier != found_at).and_then(format_instant) {
                Some(stamp) => operations.push(set("previous_unclean_at", stamp)),
                None => operations.push(remove("previous_unclean_at")),
            }
        }
        for key in ["owner_pid", "owner_started", "taskbar_state_before", "taskbar_state_applied", "taken_at", INTENDED_END] {
            operations.push(remove(key));
        }
        self.write(&operations)
    }

    /// Rename the record out of the way as `kind`, stamped `stamp`, never
    /// deleting it; a fresh record can then be written. Returns its new path.
    pub fn set_aside(&mut self, kind: SetAside, stamp: i64) -> Result<PathBuf, String> {
        let word = match kind {
            SetAside::Damaged => "damaged",
            SetAside::Foreign => "foreign",
        };
        let stamp: String = format_instant(stamp).unwrap_or_default().chars().filter(|character| *character != '-' && *character != ':').collect();
        let folder = self.path.parent().map(Path::to_path_buf).unwrap_or_default();
        for attempt in 1..10 {
            let suffix = if attempt == 1 { String::new() } else { format!("-{attempt}") };
            let target = folder.join(format!("shell-restore.{word}-{stamp}{suffix}.ini"));
            if target.exists() {
                continue;
            }
            return match std::fs::rename(&self.path, &target) {
                Ok(()) => {
                    self.baseline = Some(None);
                    self.newer = false;
                    Ok(target)
                }
                Err(error) => Err(error.to_string()),
            };
        }
        Err("every name for the set-aside record is taken".to_owned())
    }

    /// Apply `operations` over the baseline, refusing when the file changed
    /// since. A file never read is read first.
    fn write(&mut self, operations: &[StoreOperation]) -> Result<(), RecordWriteError> {
        let baseline = match self.baseline.take() {
            Some(baseline) => baseline,
            None => read_settings_bytes(&self.path).map_err(|error| RecordWriteError::Failed(error.to_string()))?,
        };
        let snapshot = snapshot_with(baseline.clone(), operations, HEADER).map_err(RecordWriteError::Failed)?;
        let paths = SettingsPaths { settings_file: self.path.clone(), backup_directory: None };
        let outcome = save_without_save_points(&paths, &snapshot);
        match outcome {
            SaveOutcome::Saved { .. } => {
                self.baseline = Some(Some(snapshot.bytes));
                Ok(())
            }
            SaveOutcome::ChangedOnDisk { .. } => Err(RecordWriteError::ChangedOnDisk),
            other => {
                self.baseline = Some(baseline);
                Err(RecordWriteError::Failed(format!("{other:?}")))
            }
        }
    }
}

fn set(key: &str, value: String) -> StoreOperation {
    StoreOperation::SetKey { section: SECTION_RESTORE.to_owned(), key: key.to_owned(), value }
}

fn remove(key: &str) -> StoreOperation {
    StoreOperation::RemoveKey { section: SECTION_RESTORE.to_owned(), key: key.to_owned() }
}
