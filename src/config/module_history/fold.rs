//! The fold: the spool's records applied to `history.ini` under the writer
//! lock, then deleted. Run when the spool holds `FOLD_AT` records, before
//! any edit, and when the writer stops. One try at the lock: another writer
//! holding it means this fold is skipped, and nothing is lost.
//!
//! The steps, and why a crash between any two is safe:
//! 1. Temporary files a day old are swept (records, payloads, thumbnails);
//!    they were never whole.
//! 2. A store a newer build wrote stops the fold: its records wait for it.
//! 3. A record file that does not read is renamed `.bad`, kept, unread.
//! 4. One save applies the records by the rules of `apply`, lists each
//!    record applied or found stale as held (`held.<name>`, so it can never
//!    apply again), adopts orphan payloads and marks the images past the
//!    payload cap dropped.
//! 5. Applied, stale and held records are deleted, refused ones set aside;
//!    a second save takes off the held list every record whose file is
//!    gone. A delete that fails leaves the record listed, and every fold
//!    tries again.
//! 6. Payloads their entry no longer keeps are deleted. On a store that was
//!    not there (the person deleted it), so is every payload and thumbnail
//!    no entry names, past the in-flight grace; on a store set aside in
//!    this save, nothing else is (its payloads wait for the next read).
//!
//! A store that is not there while a record is held open is not folded at
//! all: that record may name a payload, and a fresh store saved now would
//! adopt the person's cleared payloads at the next fold. The records wait
//! until every one reads, which a held file soon allows. A record of a
//! newer format may never read, so it does not stop the fold; it only keeps
//! the unnamed payloads from being deleted (they may be adopted later).
//! 7. The entries past the count cap are removed (`removal`), and every
//!    pending removal carried on. Entries this fold added are never cut.
//! 8. On a store that read, thumbnails a day old whose entry is gone are
//!    swept.
//!
//! Orphan adoption runs only on a store that existed and read cleanly: an
//! adopted payload is ranked by its own time, not as new.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::HistoryModule;
use super::adoption::orphans;
use super::apply::{Verdict, apply_records};
use super::caps::CapCuts;
use super::entry::HistoryEntry;
use super::entry_fields::EntryUpdate;
use super::entry_id::EntryId;
use super::payload_folder;
use super::removal::{delete_released_files, delete_unnamed, delete_unnamed_thumbnails, remove_entries};
use super::spool::{DAY, IN_FLIGHT_GRACE, record_path, scan_spool, set_aside_record, spool_folder, sweep_temporaries};
use super::store_read::{StoreCondition, StoreRead, read_store};
use super::store_save::{StoreNotSaved, save_held, take_lock};
use super::thumbnails::thumbnail_folder;
use crate::config::settings::StoreOperation;
use crate::config::write_lock::WriteLock;

/// What a fold did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoldOutcome {
    /// Records applied, or dropped as stale, and deleted.
    pub folded: usize,
    /// Updates kept in the spool for an entry not there yet.
    pub waiting: usize,
    /// Record files that did not read or were refused, renamed `.bad`.
    pub set_aside: usize,
    pub adopted: usize,
    pub evicted: usize,
    /// The store as the fold left it, removed entries included.
    pub store: StoreRead,
}

/// Fold the spool of `module`'s store in `folder` at `now` (seconds since
/// 1970 UTC); `Locked` when another writer holds the store.
pub fn fold(module: HistoryModule, folder: &Path, now: i64) -> Result<FoldOutcome, StoreNotSaved> {
    let lock = take_lock(folder)?;
    fold_held(&lock, module, folder, now)
}

/// As `fold`, for a caller that already holds the store's lock.
pub(super) fn fold_held(
    lock: &WriteLock,
    module: HistoryModule,
    folder: &Path,
    now: i64,
) -> Result<FoldOutcome, StoreNotSaved> {
    sweep_temporaries(&[spool_folder(folder), payload_folder(folder), thumbnail_folder(folder)], now);
    let before = read_store(folder).map_err(StoreNotSaved::Unreadable)?;
    if before.is_newer() {
        return Err(StoreNotSaved::Newer(before.schema));
    }
    let scan = scan_spool(folder);
    if before.condition == StoreCondition::Absent && scan.busy {
        return Ok(FoldOutcome { folded: 0, waiting: 0, set_aside: 0, adopted: 0, evicted: 0, store: before });
    }
    let mut set_aside = scan.unread.iter().filter(|path| set_aside_record(path)).count();
    let mut condition = StoreCondition::Absent;
    let mut verdicts = Vec::new();
    let mut added: Vec<HistoryEntry> = Vec::new();
    let mut adopted = 0;
    save_held(lock, module, folder, now, |read| {
        condition = read.condition;
        let mut applied = apply_records(read.clone(), &scan.records, now);
        let waiting = |id: &EntryId| {
            scan.records.iter().zip(&applied.verdicts).any(|((record, _), verdict)| *verdict == Verdict::Waiting && record.id() == id)
        };
        let found = match read.condition {
            StoreCondition::Read => orphans(folder, |id| applied.read.holds(id) || applied.read.is_removed(id) || waiting(id), now),
            _ => Vec::new(),
        };
        for entry in found {
            let section = entry.id.section();
            applied.operations.push(StoreOperation::InsertRecord { section, lines: entry.record_lines(), after: None });
            applied.read.entries.push(entry);
            adopted += 1;
        }
        let cuts = CapCuts::of(&applied.read.clone().without_removed(), &applied.added, module);
        let drops = cuts.payloads_dropped.iter().flat_map(|id| EntryUpdate::payload_dropped(id).operations());
        applied.operations.extend(drops);
        let folded = scan.records.iter().zip(&applied.verdicts).filter(|(_, verdict)| matches!(verdict, Verdict::Applied | Verdict::Stale));
        let holds: Vec<_> = folded.map(|((record, _), _)| StoreRead::hold(&record.name, now)).collect();
        applied.operations.extend(holds);
        (verdicts, added) = (applied.verdicts, applied.added);
        applied.operations
    })?;
    #[cfg(test)]
    super::crash_at(super::CrashPoint::AfterFoldSaved);
    let mut folded = 0;
    for ((_, path), verdict) in scan.records.iter().zip(&verdicts) {
        match verdict {
            Verdict::Applied | Verdict::Stale | Verdict::Held => folded += usize::from(std::fs::remove_file(path).is_ok()),
            Verdict::Refused => set_aside += usize::from(set_aside_record(path)),
            Verdict::Waiting => {}
        }
    }
    #[cfg(test)]
    super::crash_at(super::CrashPoint::AfterSpoolDeleted);
    let saved = save_held(lock, module, folder, now, |read| {
        read.held.iter().filter(|name| !record_path(folder, name).exists()).map(StoreRead::release).collect()
    })?;
    let waiting = verdicts.iter().filter(|verdict| **verdict == Verdict::Waiting).count();
    let waiting_ids: Vec<&EntryId> = scan.records.iter().zip(&verdicts).filter(|(_, verdict)| **verdict == Verdict::Waiting).map(|((record, _), _)| record.id()).collect();
    let named = |store: &StoreRead, id: &EntryId| store.holds(id) || store.is_removed(id) || waiting_ids.contains(&id);
    delete_released_files(folder, &saved);
    if condition == StoreCondition::Absent && !scan.is_unsure() {
        delete_unnamed(folder, |id| named(&saved, id), IN_FLIGHT_GRACE, now);
    }
    let evicted = CapCuts::of(&saved.clone().without_removed(), &added, module).evicted;
    let store = remove_entries(lock, module, folder, now, &evicted)?;
    if condition == StoreCondition::Read {
        delete_unnamed_thumbnails(folder, |id| named(&store, id), DAY, now);
    }
    Ok(FoldOutcome { folded, waiting, set_aside, adopted, evicted: evicted.len(), store })
}
