//! Remove and Clear: entries taken out of a store at the person's word.
//! The lock is tried up to 5 times, a pause apart, as the colour history's
//! writer does. The spool is folded first, so an edit never races a record
//! still waiting. Only the ids the caller names go: Clear names the ids its
//! own read gathered, so an entry added after that read stays. Removal
//! follows `removal`: tombstones first, so nothing brings the entries back.
//! Capture files are never touched.
//!
//! A Clear of the whole module also reaches every other copy: each payload,
//! kept text and thumbnail no spared entry or waiting record names (only
//! files younger than the in-flight grace, which a writer may be about to
//! name, are left, and none at all while a record cannot be read, since it
//! may name one), every record set aside as `.bad`, temporary files past
//! the grace, and the damaged stores set aside (`history.ini.broken-*`). A
//! Remove, or a Clear of some entries, deletes what belongs to its ids and
//! leaves the set-aside files.

// -- Std Imports --
use std::path::Path;
use std::time::Duration;

// -- Crate Imports --
use super::entry_id::EntryId;
use super::fold::fold_held;
use super::removal::{delete_unnamed, remove_entries};
use super::spool::{IN_FLIGHT_GRACE, SET_ASIDE_SUFFIX, TEMPORARY_SUFFIX, scan_spool, spool_folder, sweep_files};
use super::store_read::StoreRead;
use super::store_save::{StoreNotSaved, set_aside_files, take_lock};
use super::{HistoryModule, payload_folder};

/// How many times a purge tries the lock.
pub const PURGE_TRIES: u32 = 5;
/// The pause between two tries.
pub const PURGE_PAUSE: Duration = Duration::from_millis(50);

/// How far a purge reaches beyond the ids it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PurgeScope {
    /// Remove, or a Clear of some entries: what belongs to the ids.
    Entries,
    /// A Clear of the whole module: every other copy too.
    Everything,
}

/// What a purge did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Purge {
    /// How many of the ids named were in the store and are gone.
    pub removed: usize,
    /// The store as the purge left it, removed entries included.
    pub store: StoreRead,
}

/// Take `ids` out of `module`'s store in `folder` at `now` (seconds since
/// 1970 UTC), trying the lock `PURGE_TRIES` times `pause` apart.
pub fn purge(
    module: HistoryModule,
    folder: &Path,
    ids: &[EntryId],
    scope: PurgeScope,
    now: i64,
    pause: Duration,
) -> Result<Purge, StoreNotSaved> {
    let mut tries = 1;
    let lock = loop {
        match take_lock(folder) {
            Err(StoreNotSaved::Locked(refused)) if refused.is_held() && tries < PURGE_TRIES => {
                tries += 1;
                std::thread::sleep(pause);
            }
            taken => break taken?,
        }
    };
    let folded = fold_held(&lock, module, folder, now)?.store;
    let removed = ids.iter().filter(|id| folded.holds(id) && !folded.is_removed(id)).count();
    let store = remove_entries(&lock, module, folder, now, ids)?;
    if scope == PurgeScope::Everything {
        let waiting = scan_spool(folder);
        let spared = |id: &EntryId| {
            (store.holds(id) && !store.is_removed(id)) || waiting.records.iter().any(|(record, _)| record.id() == id)
        };
        if !waiting.is_unsure() {
            delete_unnamed(folder, spared, IN_FLIGHT_GRACE, now);
        }
        let spool = spool_folder(folder);
        sweep_files(std::slice::from_ref(&spool), SET_ASIDE_SUFFIX, i64::MIN, now);
        sweep_files(&[spool, payload_folder(folder)], TEMPORARY_SUFFIX, IN_FLIGHT_GRACE, now);
        for set_aside in set_aside_files(folder) {
            let _ = std::fs::remove_file(set_aside);
        }
    }
    Ok(Purge { removed, store })
}
