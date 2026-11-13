//! The caps a store is kept within, decided without touching a file. The
//! count cap (Hexsnap 500 entries, Hexspan 200) removes the oldest entries
//! first, ones this build does not read included. The payload cap keeps the
//! clipboard-only images of the newest 50 entries that hold one, within
//! 500 MB: going from the newest, an image that would pass 500 MB is
//! dropped and older ones that still fit are kept, so one image over 500 MB
//! alone is dropped and costs no other. A dropped image's entry stays,
//! marked as no longer keeping it. Oldest means made earliest, ties by id.
//! Entries the same save adds count as the newest whatever their time says,
//! so a clock once set ahead never makes a fresh entry the one removed.

// -- Crate Imports --
use super::HistoryModule;
use super::entry::HistoryEntry;
use super::entry_fields::EntryUpdate;
use super::entry_id::EntryId;
use super::store_read::StoreRead;
use crate::config::settings::StoreOperation;

/// The most clipboard-only images a store keeps.
pub const PAYLOAD_COUNT_CAP: usize = 50;
/// The most bytes of clipboard-only images a store keeps.
pub const PAYLOAD_BYTES_CAP: u64 = 500 * 1024 * 1024;

/// What the caps take out of a store.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CapCuts {
    /// Entries removed by the count cap, oldest first.
    pub evicted: Vec<EntryId>,
    /// Entries whose image is dropped by the payload cap, newest first.
    pub payloads_dropped: Vec<EntryId>,
}

impl CapCuts {
    /// What `read`, with `added` written by the same save, loses to
    /// `module`'s caps. Never an entry of `added`.
    pub fn of(read: &StoreRead, added: &[HistoryEntry], module: HistoryModule) -> CapCuts {
        let is_added = |id: &EntryId| added.iter().any(|entry| entry.id == *id);
        let stored: Vec<(EntryId, i64)> = read.every_entry().into_iter().filter(|(id, _)| !is_added(id)).collect();
        let room = module.count_cap().saturating_sub(added.len());
        let evicted = evicted(stored, room);
        // Ages rank the added images newer than every stored one.
        let payload = |entry: &HistoryEntry, newer: bool| Some((entry.id.clone(), (newer, entry.created), entry.kept_payload_bytes()?));
        let added_payloads = added.iter().filter_map(|entry| payload(entry, true));
        let stored_payloads = read
            .entries
            .iter()
            .filter(|entry| !evicted.contains(&entry.id) && !is_added(&entry.id))
            .filter_map(|entry| payload(entry, false));
        let payloads_dropped = payloads_dropped(added_payloads.chain(stored_payloads).collect());
        CapCuts { evicted, payloads_dropped }
    }

    /// The store operations that make the cuts.
    #[cfg_attr(not(test), expect(dead_code, reason = "the fold makes the cuts in its own steps; only tests make them as one save"))]
    pub fn operations(&self) -> Vec<StoreOperation> {
        let removals = self.evicted.iter().map(|id| StoreOperation::RemoveRecord { section: id.section() });
        let drops = self.payloads_dropped.iter().flat_map(|id| EntryUpdate::payload_dropped(id).operations());
        removals.chain(drops).collect()
    }
}

/// The entries past `cap`, oldest first, from `(id, made)` pairs.
pub fn evicted(mut entries: Vec<(EntryId, i64)>, cap: usize) -> Vec<EntryId> {
    entries.sort_by(|(left_id, left), (right_id, right)| left.cmp(right).then_with(|| left_id.cmp(right_id)));
    let over = entries.len().saturating_sub(cap);
    entries.into_iter().take(over).map(|(id, _)| id).collect()
}

/// The images past the payload cap, newest first, from `(id, age, bytes)`;
/// a greater age is newer.
pub fn payloads_dropped<Age: Ord>(mut payloads: Vec<(EntryId, Age, u64)>) -> Vec<EntryId> {
    payloads.sort_by(|(left_id, left, _), (right_id, right, _)| right.cmp(left).then_with(|| right_id.cmp(left_id)));
    let (mut kept, mut total) = (0usize, 0u64);
    let mut dropped = Vec::new();
    for (id, _, bytes) in payloads {
        let fits = kept < PAYLOAD_COUNT_CAP && total.saturating_add(bytes) <= PAYLOAD_BYTES_CAP;
        if fits {
            (kept, total) = (kept + 1, total + bytes);
        } else {
            dropped.push(id);
        }
    }
    dropped
}
