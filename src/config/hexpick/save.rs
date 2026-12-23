//! Saving Hexpick's `settings.ini`: a snapshot goes through the shipped save
//! sequence, keeping a save point of the file it replaces, under the writer
//! lock. The lock refuses at once when another writer holds it, and that is an
//! outcome of its own, so whoever saves owns the wait and the retry and can
//! say a save was refused.

// -- Std Imports --
use std::time::SystemTime;

// -- Crate Imports --
use crate::config::settings::{SaveFailed, SaveOutcome, SaveRefused, SaveSnapshot, SettingsPaths, save_snapshot};
use crate::config::write_lock::{LockRefused, WriteLock};

/// What a save of Hexpick's settings did: a save's outcomes, and the lock
/// another writer held or that could not be taken.
#[derive(Debug)]
pub enum HexpickSave {
    Saved { revision: u64, bytes: Vec<u8> },
    /// The file changed since the baseline; nothing was written.
    ChangedOnDisk { bytes: Option<Vec<u8>> },
    Refused(SaveRefused),
    Failed(SaveFailed),
    /// The writer lock was not taken; nothing was read or written.
    Locked(LockRefused),
}

impl From<SaveOutcome> for HexpickSave {
    fn from(outcome: SaveOutcome) -> HexpickSave {
        match outcome {
            SaveOutcome::Saved { revision, bytes } => HexpickSave::Saved { revision, bytes },
            SaveOutcome::ChangedOnDisk { bytes } => HexpickSave::ChangedOnDisk { bytes },
            SaveOutcome::Refused(refused) => HexpickSave::Refused(refused),
            SaveOutcome::Failed(failed) => HexpickSave::Failed(failed),
        }
    }
}

/// Save `snapshot` to `paths` through the shipped sequence, keeping a save
/// point of the file it replaces, under the writer lock, which refuses at
/// once when another writer holds it. `now` stamps the save point.
pub fn save_hexpick_snapshot(
    paths: &SettingsPaths,
    snapshot: &SaveSnapshot,
    now: SystemTime,
    first_save_of_session: bool,
) -> HexpickSave {
    match WriteLock::take(&paths.settings_file) {
        Ok(_lock) => save_snapshot(paths, snapshot, now, first_save_of_session).into(),
        Err(refused) => HexpickSave::Locked(refused),
    }
}

/// Save `store` as `save_hexpick_snapshot` does, refused first when the
/// store may not be saved. `baseline` is the file's bytes as last read or
/// written.
#[cfg(test)]
pub fn save_hexpick_settings(
    paths: &SettingsPaths,
    store: &super::store::HexpickStore,
    baseline: Option<&[u8]>,
    now: SystemTime,
    first_save_of_session: bool,
) -> Result<SaveOutcome, super::refused::HexpickRefused> {
    if let Some(refused) = store.save_refusal() {
        return Err(refused);
    }
    let snapshot = store.snapshot(baseline.map(<[u8]>::to_vec), 0);
    let _lock = WriteLock::take(&paths.settings_file).map_err(super::refused::HexpickRefused::Locked)?;
    Ok(save_snapshot(paths, &snapshot, now, first_save_of_session))
}
