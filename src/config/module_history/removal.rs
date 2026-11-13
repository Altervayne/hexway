//! Taking entries out of a store, for the count cap and for Remove and
//! Clear, without a file of ours outliving its entry and without anything
//! bringing a removed entry back. A removal first writes a tombstone for
//! each id (`removed.<id>` under `[history]`): from then on the entry is
//! hidden, and no leftover add, late update or payload revives it. Then its
//! payloads are deleted; then, only for an id none of whose payloads is
//! left, its section goes; then its thumbnails. A delete that fails (a
//! file held open) leaves the section, and every fold tries again. A
//! tombstone is dropped only once it is `TOMBSTONE_KEPT` old and nothing of
//! its id is left: no section, no payload, no spool record (read or not).
//! So a clock far ahead can age it early, but never while anything could
//! bring the entry back. Capture files are never touched.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::entry::{EntryBody, Payload};
use super::entry_id::EntryId;
use super::spool::{DAY, is_older_than, spool_ids};
use super::store_read::{StoreRead, read_store};
use super::store_save::{StoreNotSaved, save_held};
use super::thumbnails::THUMBNAIL_FOLDER_NAME;
use super::{HistoryModule, payload_folder};
use crate::config::settings::StoreOperation;
use crate::config::write_lock::WriteLock;

/// How long a tombstone is kept: longer than every grace period.
pub const TOMBSTONE_KEPT: i64 = 7 * DAY;

const ID_LENGTH: usize = 29;

/// Remove the entries `ids` from the store in `folder`, under `lock`, at
/// `now`: tombstones first, then `finish_removals`. Returns the store as
/// left.
pub(super) fn remove_entries(
    lock: &WriteLock,
    module: HistoryModule,
    folder: &Path,
    now: i64,
    ids: &[EntryId],
) -> Result<StoreRead, StoreNotSaved> {
    if !ids.is_empty() {
        save_held(lock, module, folder, now, |read| {
            ids.iter().filter(|id| read.holds(id) && !read.is_removed(id)).map(|id| StoreRead::tombstone(id, now)).collect()
        })?;
        #[cfg(test)]
        super::crash_at(super::CrashPoint::AfterTombstones);
    }
    finish_removals(lock, module, folder, now)
}

/// Carry every tombstone through: delete the payloads of each removed id,
/// then the sections with none left, then their thumbnails, and drop the
/// tombstones that are done and old.
pub(super) fn finish_removals(
    lock: &WriteLock,
    module: HistoryModule,
    folder: &Path,
    now: i64,
) -> Result<StoreRead, StoreNotSaved> {
    let read = read_store(folder).map_err(StoreNotSaved::Unreadable)?;
    if read.removed.is_empty() {
        return Ok(read);
    }
    let payloads = payload_folder(folder);
    for (id, _, path) in files_by_id(&payloads) {
        if read.is_removed(&id) {
            let _ = std::fs::remove_file(path);
        }
    }
    #[cfg(test)]
    super::crash_at(super::CrashPoint::AfterFilesDeleted);
    let left = files_by_id(&payloads);
    let has_payload = |id: &EntryId| left.iter().any(|(held, _, _)| held == id);
    let recorded = spool_ids(folder);
    let removed = save_held(lock, module, folder, now, |read| {
        let mut operations = Vec::new();
        for (id, at) in &read.removed {
            if has_payload(id) {
                continue;
            }
            if read.holds(id) {
                operations.push(StoreOperation::RemoveRecord { section: id.section() });
            } else if now.saturating_sub(*at) > TOMBSTONE_KEPT && !recorded.contains(id) {
                operations.push(StoreRead::drop_tombstone(id));
            }
        }
        operations
    })?;
    for (id, _, path) in files_by_id(&folder.join(THUMBNAIL_FOLDER_NAME)) {
        if removed.is_removed(&id) {
            let _ = std::fs::remove_file(path);
        }
    }
    Ok(removed)
}

/// Delete each payload of the store in `folder` whose entry, as `store`
/// reads, no longer keeps it, and the thumbnails of every clipboard-only
/// image the payload cap dropped. A payload no entry names is left alone.
pub(super) fn delete_released_files(folder: &Path, store: &StoreRead) {
    for (id, rest, path) in files_by_id(&payload_folder(folder)) {
        let Some(entry) = store.entry(&id) else {
            continue;
        };
        let kept = match (rest.as_str(), &entry.body) {
            (".png", _) => entry.kept_payload_bytes().is_some(),
            (".txt", EntryBody::Text(text)) => text.text_kept,
            (".txt", _) => false,
            _ => true,
        };
        if !kept {
            let _ = std::fs::remove_file(path);
        }
    }
    // An image no longer kept keeps no thumbnail of it either.
    for (id, _, path) in files_by_id(&folder.join(THUMBNAIL_FOLDER_NAME)) {
        let dropped = store.entry(&id).is_some_and(|entry| {
            matches!(&entry.body, EntryBody::Screenshot(shot) if shot.payload == Some(Payload::Dropped) && shot.file.is_none())
        });
        if dropped {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Delete each payload and thumbnail of the store in `folder` whose id
/// `named` does not hold and that is older than `seconds` at `now`.
pub(super) fn delete_unnamed(folder: &Path, named: impl Fn(&EntryId) -> bool, seconds: i64, now: i64) {
    delete_unnamed_in(&[payload_folder(folder), folder.join(THUMBNAIL_FOLDER_NAME)], &named, seconds, now);
}

/// As `delete_unnamed`, for thumbnails only.
pub(super) fn delete_unnamed_thumbnails(folder: &Path, named: impl Fn(&EntryId) -> bool, seconds: i64, now: i64) {
    delete_unnamed_in(&[folder.join(THUMBNAIL_FOLDER_NAME)], &named, seconds, now);
}

fn delete_unnamed_in(directories: &[PathBuf], named: &dyn Fn(&EntryId) -> bool, seconds: i64, now: i64) {
    for directory in directories {
        for (id, _, path) in files_by_id(directory) {
            if !named(&id) && (seconds == i64::MIN || is_older_than(&path, seconds, now)) {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

/// Every file in `directory` whose name starts with an entry id: the id,
/// the rest of the name and the path.
pub(super) fn files_by_id(directory: &Path) -> Vec<(EntryId, String, PathBuf)> {
    let Ok(listed) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    listed
        .filter_map(|item| {
            let path = item.ok()?.path();
            let name = path.file_name()?.to_str()?;
            let id = EntryId::parse(name.get(..ID_LENGTH)?)?;
            let rest = name.get(ID_LENGTH..)?.to_owned();
            Some((id, rest, path))
        })
        .collect()
}
