//! How spool records apply to a store: one function, used by the fold
//! under the lock and by the merged read in memory, so what the person sees
//! before a fold is what the fold writes. Every add comes first, then the
//! updates in record order (written, writer, sequence), so an update
//! written ahead of its add still applies with it.
//!
//! Per record, a verdict:
//! - a record the store lists as held was already folded: it is never
//!   applied again, only its delete retried;
//! - an add whose id the store holds, or removed, is stale;
//! - an update for a removed id, or for an entry whose section has a bad
//!   line, is stale;
//! - an update that would leave its entry unreadable (a required key
//!   emptied or broken), or that sets `text_kept`, or `payload_bytes` on an
//!   entry that keeps no image, is refused: a payload is attached by its add
//!   only, and only an image kept may take a new size;
//! - an update for an id not there waits until its id is a day old, then
//!   is stale;
//! - anything else applies, an update for an entry of a kind this build
//!   does not read as its raw keys, so a downgrade loses nothing.
//!
//! Staleness never compares clocks: a record written while the clock was
//! behind still applies.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::entry::{EntryBody, HistoryEntry, Payload};
use super::spool::DAY;
use super::spool_record::{RecordAction, SpoolRecord};
use super::store_read::{OtherEntry, StoreRead};
use crate::config::settings::StoreOperation;
use crate::config::state_file::parse_instant;

/// Whether setting `key` on `entry` attaches a payload: kept text always
/// does, the size of a kept image unless `entry` keeps one already.
fn attaches(entry: &HistoryEntry, key: &str) -> bool {
    let keeps_image = matches!(&entry.body, EntryBody::Screenshot(shot) if matches!(shot.payload, Some(Payload::Kept { .. })));
    key == "text_kept" || (key == "payload_bytes" && !keeps_image)
}

/// What became of one record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Applied,
    /// Nothing to do: delete it unapplied.
    Stale,
    /// Folded before and listed as held: only its delete is retried.
    Held,
    /// Kept for an entry not there yet.
    Waiting,
    /// It would break its entry: set it aside.
    Refused,
}

/// Records applied to a store.
pub(super) struct Applied {
    /// The store with the records applied, in memory.
    pub(super) read: StoreRead,
    /// One verdict per record, in the order given.
    pub(super) verdicts: Vec<Verdict>,
    /// The entries the adds brought.
    pub(super) added: Vec<HistoryEntry>,
    /// The store operations that write the same.
    pub(super) operations: Vec<StoreOperation>,
}

/// Apply `records`, in fold order, to `read` at `now` (seconds since 1970
/// UTC).
pub(super) fn apply_records(read: StoreRead, records: &[(SpoolRecord, PathBuf)], now: i64) -> Applied {
    let mut applied = Applied { read, verdicts: vec![Verdict::Stale; records.len()], added: Vec::new(), operations: Vec::new() };
    let adds_first = records.iter().enumerate().filter(|(_, (record, _))| record.action == RecordAction::Add);
    let then_updates = records.iter().enumerate().filter(|(_, (record, _))| record.action == RecordAction::Update);
    for (index, (record, _)) in adds_first.chain(then_updates) {
        applied.verdicts[index] = match record.action {
            _ if applied.read.is_held(&record.name) => Verdict::Held,
            RecordAction::Add => applied.add(record),
            RecordAction::Update => applied.update(record, now),
        };
    }
    applied
}

impl Applied {
    fn add(&mut self, record: &SpoolRecord) -> Verdict {
        let id = record.id();
        if self.read.holds(id) || self.read.is_removed(id) {
            return Verdict::Stale;
        }
        let lines = record.record_lines();
        self.operations.push(StoreOperation::InsertRecord { section: id.section(), lines, after: None });
        match record.entry() {
            Some(entry) => {
                self.read.entries.push(entry.clone());
                self.added.push(entry);
            }
            None => {
                let created = record.keys.iter().find(|(key, _)| key == "created").and_then(|(_, value)| parse_instant(value));
                self.read.others.push(OtherEntry { id: id.clone(), created, intact: true });
            }
        }
        Verdict::Applied
    }

    fn update(&mut self, record: &SpoolRecord, now: i64) -> Verdict {
        let id = record.id();
        if self.read.is_removed(id) {
            return Verdict::Stale;
        }
        let update = record.as_update();
        if let Some(position) = self.read.entries.iter().position(|entry| entry.id == *id) {
            let entry = &self.read.entries[position];
            let attaches = record.keys.iter().any(|(key, value)| !value.is_empty() && attaches(entry, key));
            let Some(updated) = self.read.entries[position].updated(&update).filter(|_| !attaches) else {
                return Verdict::Refused;
            };
            self.read.entries[position] = updated;
            self.operations.extend(update.operations());
            return Verdict::Applied;
        }
        match self.read.others.iter().find(|other| other.id == *id) {
            Some(other) if other.intact => {
                self.operations.extend(update.operations());
                Verdict::Applied
            }
            Some(_) => Verdict::Stale,
            None if id.instant().is_none_or(|made| now.saturating_sub(made) > DAY) => Verdict::Stale,
            None => Verdict::Waiting,
        }
    }
}
