//! Writing `settings.ini`. A save never trusts a write until it reads back: the
//! snapshot goes to a temporary file beside the target, is read again and
//! compared line by line, the file it replaces is kept as a save point, and only
//! then does a rename put it in place. Before any of that, the bytes on disk are
//! compared with the ones Hexway last loaded or wrote; if they differ, someone
//! edited the file, and the save stops so the caller can reload and replay.

// -- Std Imports --
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::backup::take_rolling_backup;
use super::pinned_backup::{BackupPin, take_pinned_backups};
use crate::config::decode::decode;

// A `settings.ini` larger than this is not read: a runaway file at that path
// must not exhaust memory.
pub(in crate::config) const MAXIMUM_SETTINGS_FILE_BYTES: u64 = 8 * 1024 * 1024;

/// Where a test makes a save stop dead, as a crash would.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CrashPoint {
    /// Halfway through writing the temporary file.
    DuringTemporaryWrite,
    /// With the temporary file written and read back, before the rename.
    BeforeReplace,
}

#[cfg(test)]
thread_local! {
    pub(super) static SIMULATED_CRASH: std::cell::Cell<Option<CrashPoint>> =
        const { std::cell::Cell::new(None) };
}

// ##########
// # Inputs #
// ##########

/// Where settings are saved: the file, and the per-machine folder its save
/// points go to, when there is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsPaths {
    pub settings_file: PathBuf,
    pub backup_directory: Option<PathBuf>,
}

impl SettingsPaths {
    /// The temporary file a save writes first, beside the target so the rename
    /// stays on one volume.
    pub fn temporary_file(&self) -> PathBuf {
        let mut name = self.settings_file.as_os_str().to_owned();
        name.push(".tmp");
        PathBuf::from(name)
    }

    /// The folder the settings file lives in.
    pub fn folder(&self) -> Option<&Path> {
        self.settings_file.parent()
    }
}

/// One state of the store, handed to the writer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveSnapshot {
    pub revision: u64,
    /// The serialised file.
    pub bytes: Vec<u8>,
    /// The store's lines, which the written file must read back as.
    pub lines: Vec<String>,
    /// The bytes Hexway last loaded or wrote, or `None` when there was no file.
    pub baseline: Option<Vec<u8>>,
    /// The pinned save points the save takes of the file it replaces.
    pub pins: Vec<BackupPin>,
}

// ############
// # Outcomes #
// ############

/// The step of a save that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveStep {
    ReadCurrent,
    CreateFolder,
    WriteTemporary,
    ReadBack,
    Backup,
    Replace,
}

/// Why a save is not attempted. The change still applies until Hexway restarts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveRefused {
    FailedToLoad,
    UndecodableLines { line: usize },
    ExtraByteOrderMark,
    UnsupportedSchema { found: String },
    NoSettingsPath,
    NoBackupLocation,
    ReadOnly,
}

/// Why a save was attempted and did not land. The previous file is unchanged.
#[derive(Debug)]
pub enum SaveFailed {
    Io { step: SaveStep, error: io::Error },
    ReadBackMismatch,
}

/// What a save did.
#[derive(Debug)]
pub enum SaveOutcome {
    /// The file now holds `bytes`: the new baseline.
    Saved {
        revision: u64,
        bytes: Vec<u8>,
    },
    /// The file changed since the baseline; nothing was written.
    ChangedOnDisk {
        bytes: Option<Vec<u8>>,
    },
    Refused(SaveRefused),
    Failed(SaveFailed),
}

// #######################
// # Saving the snapshot #
// #######################

/// Save `snapshot` to `paths`, taking a save point of the file it replaces.
/// `now` stamps the save point; `first_save_of_session` always takes one.
pub fn save_snapshot(
    paths: &SettingsPaths,
    snapshot: &SaveSnapshot,
    now: SystemTime,
    first_save_of_session: bool,
) -> SaveOutcome {
    let Some(backup_directory) = &paths.backup_directory else {
        return SaveOutcome::Refused(SaveRefused::NoBackupLocation);
    };
    let current = match read_settings_bytes(&paths.settings_file) {
        Ok(current) => current,
        Err(error) => return failed(SaveStep::ReadCurrent, error),
    };
    if current != snapshot.baseline {
        return SaveOutcome::ChangedOnDisk { bytes: current };
    }
    if current.as_deref() == Some(snapshot.bytes.as_slice()) {
        return SaveOutcome::Saved {
            revision: snapshot.revision,
            bytes: snapshot.bytes.clone(),
        };
    }
    if current.is_some() {
        let read_only = std::fs::metadata(&paths.settings_file)
            .is_ok_and(|metadata| metadata.permissions().readonly());
        if read_only {
            return SaveOutcome::Refused(SaveRefused::ReadOnly);
        }
    }

    if let Some(folder) = paths.folder() {
        if let Err(error) = std::fs::create_dir_all(folder) {
            return failed(SaveStep::CreateFolder, error);
        }
    }
    let temporary = paths.temporary_file();
    let now_seconds = now
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let replaced = current.as_deref().unwrap_or_default();
    let outcome = write_through_temporary(paths, snapshot, &temporary, current.is_some(), || {
        take_pinned_backups(replaced, backup_directory, now_seconds, &snapshot.pins)?;
        take_rolling_backup(
            &paths.settings_file,
            backup_directory,
            now_seconds,
            first_save_of_session,
        )
    });
    if !matches!(outcome, SaveOutcome::Saved { .. }) {
        let _ = std::fs::remove_file(&temporary);
    }
    outcome
}

/// Write the temporary file, read it back, take the save point, and rename it
/// over the target.
pub(super) fn write_through_temporary(
    paths: &SettingsPaths,
    snapshot: &SaveSnapshot,
    temporary: &Path,
    target_exists: bool,
    take_backup: impl FnOnce() -> io::Result<()>,
) -> SaveOutcome {
    let written = std::fs::File::create(temporary).and_then(|mut file| {
        #[cfg(test)]
        if SIMULATED_CRASH.get() == Some(CrashPoint::DuringTemporaryWrite) {
            file.write_all(&snapshot.bytes[..snapshot.bytes.len() / 2])?;
            panic!("simulated crash during the temporary write");
        }
        file.write_all(&snapshot.bytes)?;
        file.sync_all()
    });
    if let Err(error) = written {
        return failed(SaveStep::WriteTemporary, error);
    }

    let read_back = match std::fs::read(temporary) {
        Ok(bytes) => bytes,
        Err(error) => return failed(SaveStep::ReadBack, error),
    };
    let read_back_lines: Option<Vec<String>> = decode(&read_back)
        .ok()
        .map(|text| text.lines.into_iter().map(|line| line.text).collect());
    if read_back_lines.as_ref() != Some(&snapshot.lines) {
        return SaveOutcome::Failed(SaveFailed::ReadBackMismatch);
    }

    if target_exists {
        if let Err(error) = take_backup() {
            return failed(SaveStep::Backup, error);
        }
    }
    #[cfg(test)]
    if SIMULATED_CRASH.get() == Some(CrashPoint::BeforeReplace) {
        panic!("simulated crash before the rename");
    }
    if let Err(error) = std::fs::rename(temporary, &paths.settings_file) {
        return failed(SaveStep::Replace, error);
    }
    SaveOutcome::Saved {
        revision: snapshot.revision,
        bytes: read_back,
    }
}

pub(super) fn failed(step: SaveStep, error: io::Error) -> SaveOutcome {
    SaveOutcome::Failed(SaveFailed::Io { step, error })
}

/// The bytes of a settings file, `None` when there is none. A file over the size
/// cap is an error, never read.
pub fn read_settings_bytes(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match std::fs::metadata(path) {
        Ok(metadata) if metadata.len() > MAXIMUM_SETTINGS_FILE_BYTES => {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "the file is over the 8 MB settings cap",
            ));
        }
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    }
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SaveFailed, SaveOutcome, SaveRefused, SaveSnapshot, SettingsPaths, save_snapshot};
    use crate::config::scratch::ScratchDirectory;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    // 2026-10-06T12:00:00Z.
    const NOON: Duration = Duration::from_secs(1_791_288_000);

    fn paths(scratch: &ScratchDirectory) -> SettingsPaths {
        SettingsPaths {
            settings_file: scratch
                .path
                .join("Roaming")
                .join("Hexway")
                .join("settings.ini"),
            backup_directory: Some(scratch.path.join("Local").join("Hexway").join("backups")),
        }
    }

    fn snapshot(text: &str, baseline: Option<&[u8]>) -> SaveSnapshot {
        SaveSnapshot {
            revision: 7,
            bytes: text.as_bytes().to_vec(),
            lines: text.lines().map(str::to_owned).collect(),
            baseline: baseline.map(<[u8]>::to_vec),
            pins: Vec::new(),
        }
    }

    fn backups(paths: &SettingsPaths) -> usize {
        std::fs::read_dir(paths.backup_directory.as_ref().unwrap())
            .map(|entries| entries.count())
            .unwrap_or(0)
    }

    #[test]
    fn the_first_save_creates_the_file_and_takes_no_backup() {
        let scratch = ScratchDirectory::new("save_first");
        let paths = paths(&scratch);
        let outcome = save_snapshot(
            &paths,
            &snapshot("[look]\r\nform = islands\r\n", None),
            UNIX_EPOCH + NOON,
            true,
        );
        assert!(
            matches!(outcome, SaveOutcome::Saved { revision: 7, .. }),
            "{outcome:?}"
        );
        assert_eq!(
            std::fs::read(&paths.settings_file).unwrap(),
            b"[look]\r\nform = islands\r\n"
        );
        assert!(!paths.temporary_file().exists());
        assert_eq!(backups(&paths), 0);
    }

    #[test]
    fn a_later_save_keeps_the_previous_file_as_a_save_point() {
        let scratch = ScratchDirectory::new("save_backup");
        let paths = paths(&scratch);
        let old = b"[look]\r\nform = docked\r\n";
        std::fs::create_dir_all(paths.folder().unwrap()).unwrap();
        std::fs::write(&paths.settings_file, old).unwrap();
        let outcome = save_snapshot(
            &paths,
            &snapshot("[look]\r\nform = islands\r\n", Some(old)),
            UNIX_EPOCH + NOON,
            true,
        );
        assert!(matches!(outcome, SaveOutcome::Saved { .. }), "{outcome:?}");
        assert_eq!(backups(&paths), 1);
        let backup = paths
            .backup_directory
            .as_ref()
            .unwrap()
            .join("settings-20261006T120000Z.ini");
        assert_eq!(std::fs::read(backup).unwrap(), old);
    }

    #[test]
    fn a_file_changed_since_the_baseline_is_not_written() {
        let scratch = ScratchDirectory::new("save_clobber");
        let paths = paths(&scratch);
        std::fs::create_dir_all(paths.folder().unwrap()).unwrap();
        std::fs::write(&paths.settings_file, b"; hand edit\r\n").unwrap();
        let outcome = save_snapshot(
            &paths,
            &snapshot("[look]\r\n", Some(b"[look]\r\n")),
            UNIX_EPOCH + NOON,
            false,
        );
        match outcome {
            SaveOutcome::ChangedOnDisk { bytes } => {
                assert_eq!(bytes.as_deref(), Some(&b"; hand edit\r\n"[..]))
            }
            other => panic!("expected a change on disk, got {other:?}"),
        }
        assert_eq!(
            std::fs::read(&paths.settings_file).unwrap(),
            b"; hand edit\r\n"
        );
        let never_created = SettingsPaths {
            settings_file: scratch.path.join("never").join("settings.ini"),
            ..paths
        };
        let deleted = save_snapshot(
            &never_created,
            &snapshot("[look]\r\n", Some(b"x")),
            SystemTime::now(),
            false,
        );
        assert!(matches!(
            deleted,
            SaveOutcome::ChangedOnDisk { bytes: None }
        ));
    }

    #[test]
    fn a_read_back_mismatch_leaves_the_old_file_byte_identical() {
        let scratch = ScratchDirectory::new("save_mismatch");
        let paths = paths(&scratch);
        let old = b"[look]\r\nform = docked\r\n";
        std::fs::create_dir_all(paths.folder().unwrap()).unwrap();
        std::fs::write(&paths.settings_file, old).unwrap();
        let mut corrupt = snapshot("[look]\r\nform = islands\r\n", Some(old));
        corrupt.bytes = b"[look]\r\nform = isl".to_vec();
        let outcome = save_snapshot(&paths, &corrupt, UNIX_EPOCH + NOON, true);
        assert!(
            matches!(outcome, SaveOutcome::Failed(SaveFailed::ReadBackMismatch)),
            "{outcome:?}"
        );
        assert_eq!(std::fs::read(&paths.settings_file).unwrap(), old);
        assert!(!paths.temporary_file().exists());
    }

    #[test]
    fn a_read_only_file_and_a_missing_backup_folder_are_refused() {
        let scratch = ScratchDirectory::new("save_refused");
        let paths = paths(&scratch);
        let old = b"[look]\r\n";
        std::fs::create_dir_all(paths.folder().unwrap()).unwrap();
        std::fs::write(&paths.settings_file, old).unwrap();
        let mut permissions = std::fs::metadata(&paths.settings_file)
            .unwrap()
            .permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&paths.settings_file, permissions.clone()).unwrap();
        let outcome = save_snapshot(
            &paths,
            &snapshot("[look]\r\nform = islands\r\n", Some(old)),
            UNIX_EPOCH + NOON,
            true,
        );
        assert!(
            matches!(outcome, SaveOutcome::Refused(SaveRefused::ReadOnly)),
            "{outcome:?}"
        );
        assert!(
            std::fs::metadata(&paths.settings_file)
                .unwrap()
                .permissions()
                .readonly()
        );
        #[expect(
            clippy::permissions_set_readonly_false,
            reason = "the scratch file must be deletable"
        )]
        permissions.set_readonly(false);
        std::fs::set_permissions(&paths.settings_file, permissions).unwrap();

        let no_backups = SettingsPaths {
            backup_directory: None,
            ..paths
        };
        let outcome = save_snapshot(
            &no_backups,
            &snapshot("[look]\r\n", Some(old)),
            UNIX_EPOCH + NOON,
            true,
        );
        assert!(matches!(
            outcome,
            SaveOutcome::Refused(SaveRefused::NoBackupLocation)
        ));
    }
}
