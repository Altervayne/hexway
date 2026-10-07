//! Saving a file Hexway owns alone through the shipped sequence (the bytes on
//! disk compared with the last ones read, a temporary file that must read
//! back, then the rename) with no save point: for a file whose loss costs a
//! question again, never anything the person set.

// -- Crate Imports --
use super::save::{
    SaveOutcome, SaveRefused, SaveSnapshot, SaveStep, SettingsPaths, failed, read_settings_bytes,
    write_through_temporary,
};

/// Save `snapshot` to `paths` through the same checks and temporary file, but
/// keep no save point: for a file whose loss costs a question, never intent.
pub(in crate::config) fn save_without_save_points(
    paths: &SettingsPaths,
    snapshot: &SaveSnapshot,
) -> SaveOutcome {
    let current = match read_settings_bytes(&paths.settings_file) {
        Ok(current) => current,
        Err(error) => return failed(SaveStep::ReadCurrent, error),
    };
    if current != snapshot.baseline {
        return SaveOutcome::ChangedOnDisk { bytes: current };
    }
    let read_only = current.is_some()
        && std::fs::metadata(&paths.settings_file)
            .is_ok_and(|metadata| metadata.permissions().readonly());
    if read_only {
        return SaveOutcome::Refused(SaveRefused::ReadOnly);
    }
    if let Some(folder) = paths.folder() {
        if let Err(error) = std::fs::create_dir_all(folder) {
            return failed(SaveStep::CreateFolder, error);
        }
    }
    let temporary = paths.temporary_file();
    let outcome =
        write_through_temporary(paths, snapshot, &temporary, current.is_some(), || Ok(()));
    if !matches!(outcome, SaveOutcome::Saved { .. }) {
        let _ = std::fs::remove_file(&temporary);
    }
    outcome
}
