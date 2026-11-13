//! Saving a store's `history.ini` under the writer lock. The file is read
//! again with the lock held and the operations planned against what it
//! holds, so a change another process made is never lost. Only the keys and
//! sections an operation names change: a key or entry this build does not
//! read stays where it was, and a key change for an entry that is not there
//! is skipped. A file a newer build wrote is never saved. A broken file, or
//! one over the 8 MB read cap, is renamed
//! `history.ini.broken-<yyyymmdd-hhmmss>` (with `-2` and on when that name
//! is taken), never written over, and a fresh one is started; it and the
//! two others last written are kept, older ones deleted. No save point is
//! kept: it is state, not intent.

// -- Std Imports --
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

// -- Crate Imports --
use super::entry_id::{EntryId, compact_instant};
use super::store_read::{KEY_SCHEMA, SCHEMA, SECTION_HISTORY, StoreCondition, StoreRead};
use super::{HistoryModule, STORE_FILE_NAME, store_path};
use crate::config::settings::{
    SaveOutcome, SettingsPaths, StoreOperation, read_settings_bytes, save_without_save_points,
};
use crate::config::state_file::snapshot_with;
use crate::config::write_lock::{LockRefused, WriteLock};

// The most names tried when setting a broken file aside within one second.
const SET_ASIDE_TRIES: u32 = 100;
// How many files set aside are kept: the one just set aside and the newest
// others by their write time, whatever the clock in their names says.
const SET_ASIDE_KEPT: usize = 3;

/// Why a save wrote nothing. The file on disk is as it was, except that a
/// broken file may have been set aside.
#[derive(Debug)]
pub enum StoreNotSaved {
    Locked(LockRefused),
    /// The file is there but could not be read, so it is kept.
    Unreadable(io::Error),
    /// A newer build wrote it, with this schema.
    Newer(u32),
    /// A broken file could not be set aside, so it is kept.
    NotSetAside(io::Error),
    Failed(String),
}

impl std::fmt::Display for StoreNotSaved {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreNotSaved::Locked(refused) => write!(formatter, "history.ini was not saved: {refused}"),
            StoreNotSaved::Unreadable(error) => {
                write!(formatter, "history.ini could not be read ({error}); it is kept as it is")
            }
            StoreNotSaved::Newer(schema) => {
                write!(formatter, "history.ini was written by a newer version (schema {schema}); it is kept as it is")
            }
            StoreNotSaved::NotSetAside(error) => {
                write!(formatter, "history.ini does not read and could not be set aside ({error}); it is kept as it is")
            }
            StoreNotSaved::Failed(reason) => write!(formatter, "history.ini was not saved: {reason}"),
        }
    }
}

/// Save the store of `module` in `folder` with the operations `plan` makes
/// of what the file holds under the lock. `now` (seconds since 1970 UTC)
/// names a broken file set aside. Returns the store as written.
#[cfg_attr(not(test), expect(dead_code, reason = "nothing edits a store but the fold and the purge"))]
pub fn save_store(
    module: HistoryModule,
    folder: &Path,
    now: i64,
    plan: impl FnOnce(&StoreRead) -> Vec<StoreOperation>,
) -> Result<StoreRead, StoreNotSaved> {
    let lock = take_lock(folder)?;
    save_held(&lock, module, folder, now, plan)
}

/// The writer lock of the store in `folder`, or why it was not taken.
pub(super) fn take_lock(folder: &Path) -> Result<WriteLock, StoreNotSaved> {
    WriteLock::take(&store_path(folder)).map_err(StoreNotSaved::Locked)
}

/// As `save_store`, for a caller that already holds the store's lock. A
/// plan with nothing to change on a store that read writes nothing.
pub(super) fn save_held(
    _lock: &WriteLock,
    module: HistoryModule,
    folder: &Path,
    now: i64,
    plan: impl FnOnce(&StoreRead) -> Vec<StoreOperation>,
) -> Result<StoreRead, StoreNotSaved> {
    let path = store_path(folder);
    let (mut current, mut read) = match read_settings_bytes(&path) {
        Ok(current) => {
            let read = StoreRead::from_bytes(current.as_deref());
            (current, read)
        }
        Err(error) if is_over_cap(&error) => (None, StoreRead::holding_nothing(StoreCondition::Broken)),
        Err(error) => return Err(StoreNotSaved::Unreadable(error)),
    };
    if read.is_newer() {
        return Err(StoreNotSaved::Newer(read.schema));
    }
    if read.condition == StoreCondition::Broken {
        set_aside(&path, now).map_err(StoreNotSaved::NotSetAside)?;
        current = None;
        read = StoreRead::holding_nothing(StoreCondition::SetAside);
    }
    let planned = applicable(&read, plan(&read));
    if planned.is_empty() && read.condition == StoreCondition::Read {
        return Ok(read);
    }
    let schema = StoreOperation::SetKey {
        section: SECTION_HISTORY.to_owned(),
        key: KEY_SCHEMA.to_owned(),
        value: SCHEMA.to_string(),
    };
    let mut operations = vec![schema];
    operations.extend(planned);
    let snapshot = snapshot_with(current, &operations, module.header()).map_err(StoreNotSaved::Failed)?;
    let paths = SettingsPaths { settings_file: path, backup_directory: None };
    match save_without_save_points(&paths, &snapshot) {
        SaveOutcome::Saved { bytes, .. } => Ok(StoreRead::from_bytes(Some(&bytes))),
        SaveOutcome::ChangedOnDisk { .. } => Err(StoreNotSaved::Failed("history.ini changed while it was saved".to_owned())),
        SaveOutcome::Refused(refused) => Err(StoreNotSaved::Failed(format!("{refused:?}"))),
        SaveOutcome::Failed(failed) => Err(StoreNotSaved::Failed(format!("{failed:?}"))),
    }
}

/// The operations of `planned` that touch only entries that will be there:
/// a key is set or taken out only in an entry whose section is intact (read
/// or of a kind this build does not read), or that an earlier
/// operation of this save added, and not since removed. Any other key change
/// is skipped, since setting a key in a missing section would start a stub
/// entry, and one in a section with a bad line would refuse the whole save.
fn applicable(read: &StoreRead, planned: Vec<StoreOperation>) -> Vec<StoreOperation> {
    let intact_others = read.others.iter().filter(|other| other.intact).map(|other| other.id.clone());
    let mut live: Vec<EntryId> = read.entries.iter().map(|entry| entry.id.clone()).chain(intact_others).collect();
    let present = |id: &EntryId| read.entries.iter().any(|entry| entry.id == *id) || read.others.iter().any(|other| other.id == *id);
    planned
        .into_iter()
        .filter(|operation| match operation {
            StoreOperation::InsertRecord { section, .. } => {
                if let Some(id) = EntryId::from_section(section).filter(|id| !present(id)) {
                    live.push(id);
                }
                true
            }
            StoreOperation::RemoveRecord { section } => {
                let id = EntryId::from_section(section);
                live.retain(|kept| Some(kept) != id.as_ref());
                true
            }
            StoreOperation::SetKey { section, .. } | StoreOperation::RemoveKey { section, .. } => {
                EntryId::from_section(section).is_none_or(|id| live.contains(&id))
            }
        })
        .collect()
}

/// Rename the broken file at `path` to the first free set-aside name.
fn set_aside(path: &Path, now: i64) -> io::Result<PathBuf> {
    let stamp = compact_instant(now).unwrap_or_else(|| "00000000-000000".to_owned());
    let free = (1..=SET_ASIDE_TRIES)
        .map(|number| {
            let mut name = path.as_os_str().to_owned();
            name.push(format!(".broken-{stamp}"));
            if number > 1 {
                name.push(format!("-{number}"));
            }
            PathBuf::from(name)
        })
        .find(|candidate| !candidate.exists())
        .ok_or_else(|| io::Error::new(io::ErrorKind::AlreadyExists, "every set-aside name is taken"))?;
    std::fs::rename(path, &free)?;
    eprintln!("hexway: a history.ini that did not read was set aside and a new one started");
    let mut older: Vec<(SystemTime, PathBuf)> = set_aside_files(path.parent().unwrap_or(Path::new(".")))
        .into_iter()
        .filter(|candidate| *candidate != free)
        .filter_map(|candidate| Some((std::fs::metadata(&candidate).ok()?.modified().ok()?, candidate)))
        .collect();
    older.sort_by(|(left, _), (right, _)| right.cmp(left));
    for (_, old) in older.into_iter().skip(SET_ASIDE_KEPT - 1) {
        let _ = std::fs::remove_file(old);
    }
    Ok(free)
}

/// Every store set aside in `folder`.
pub(super) fn set_aside_files(folder: &Path) -> Vec<PathBuf> {
    let Ok(listed) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let prefix = format!("{STORE_FILE_NAME}.broken-");
    listed
        .filter_map(|item| {
            let path = item.ok()?.path();
            path.file_name()?.to_str()?.starts_with(&prefix).then_some(path)
        })
        .collect()
}

/// Whether a read refused the file for being over the 8 MB cap: such a
/// store is set aside like a broken one.
pub(super) fn is_over_cap(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::InvalidData
}
