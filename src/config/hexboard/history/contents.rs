//! What the store holds, as read: the listed items, newest first, and what
//! could not be read but is kept.

// -- Std Imports --
use std::collections::{BTreeMap, BTreeSet};

// -- Crate Imports --
use super::stored_item::encode;
use super::tagged::{Malformed, Record, push};
use crate::hexboard::{Item, Limits, move_to_front};

/// The index record that holds one item.
pub(super) const TAG_ITEM: u16 = 1;
/// Present while a rebuilt list has not been acknowledged; its value is empty.
pub(super) const TAG_REBUILT: u16 = 2;
/// The id of a deleted item whose file is still there.
pub(super) const TAG_DELETED: u16 = 3;
/// The limits last applied: the items, the days, then the bytes.
pub(super) const TAG_APPLIED: u16 = 4;
/// The clock's marks: the last time seen, then the one before its last jump,
/// 0 when there was none.
pub(super) const TAG_CLOCK: u16 = 5;
/// The id of an item set aside as damaged, then when its wait began.
pub(super) const TAG_ASIDE: u16 = 6;
/// Beside the clock's marks, when any is set: how long it was right since its
/// last move was trusted, then the time of a move not trusted yet, 0 for none,
/// and how long Hexway ran since.
pub(super) const TAG_CLOCK_RUN: u16 = 7;

/// How the store read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreCondition {
    /// There is no history yet.
    Empty,
    Read,
    /// The index was damaged or gone, and the list comes from the items' own
    /// files: as first copied, so without their pins. It stays so in the index
    /// until `acknowledge`.
    Rebuilt,
    /// A newer Hexboard wrote it; what reads is listed and nothing is written.
    Newer,
    /// The key does not unwrap. The next write moves the store aside.
    KeyLost,
    /// The index or the key could not be read now.
    Unavailable,
}

/// What tells a clock that is wrong: times in UTC milliseconds, and running
/// times in milliseconds, added up over the runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockMarks {
    /// The last time the clock was trusted.
    pub seen: u64,
    /// The time it should have shown when its last move forward was trusted,
    /// until it was right for a day.
    pub before: Option<u64>,
    /// How long it was right since then.
    pub right_for: u64,
    /// Set while it is not trusted.
    pub moved: Option<ClockMove>,
}

/// A clock that moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockMove {
    /// What it showed when last looked at.
    pub at: u64,
    /// How long Hexway ran with it there.
    pub ran: u64,
}

/// One listed item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub item: Item,
    /// Its file was found damaged and renamed; only its place in the list is
    /// left.
    pub damaged: bool,
    /// Its fields this build does not know.
    pub(super) others: Vec<Record>,
}

/// The whole list. A change edits `entries` and `classifier`; an entry taken
/// out has its files deleted, and `condition` is only read.
#[derive(Clone, Debug)]
pub struct Contents {
    pub entries: Vec<Entry>,
    /// The version of the rules that gave the items their kinds, 0 when it is
    /// not known. Whoever derives the kinds again sets it.
    pub classifier: u8,
    pub condition: StoreCondition,
    /// The limits in force since the last time some were applied, when known.
    pub applied: Option<Limits>,
    pub clock: Option<ClockMarks>,
    /// Set by a change once the clock is trusted: files set aside as damaged
    /// long ago are deleted with it.
    pub drop_damage: bool,
    /// Files nothing lists that could not be read now. They stay, and are
    /// listed once they read.
    pub unread: usize,
    /// Files of deleted items that another program held. They are not listed,
    /// and each save tries again.
    pub files_left: usize,
    /// Index records this build does not read, kept as they are.
    pub(super) others: Vec<Record>,
    /// Deleted items whose file is still there: no more than there are files.
    pub(super) deleted: BTreeSet<u64>,
    /// When the wait of each item set aside as damaged began.
    pub(super) aside: BTreeMap<u64, u64>,
    /// Files to set aside: their header does not open and nothing lists them, or
    /// their content does not and another item holds it.
    pub(super) unlisted: BTreeSet<u64>,
    /// Whether the index file itself did not read.
    pub(super) index_damaged: bool,
    /// Whether the list differs from the one the index holds.
    pub(super) corrected: bool,
}

impl AsMut<Item> for Entry {
    fn as_mut(&mut self) -> &mut Item {
        &mut self.item
    }
}

impl Entry {
    pub(super) fn new(item: Item, others: Vec<Record>) -> Entry {
        Entry { item, damaged: false, others }
    }
}

impl Contents {
    pub(super) fn holding_nothing(condition: StoreCondition) -> Contents {
        Contents {
            entries: Vec::new(),
            classifier: 0,
            condition,
            applied: None,
            clock: None,
            drop_damage: false,
            unread: 0,
            files_left: 0,
            others: Vec::new(),
            deleted: BTreeSet::new(),
            aside: BTreeMap::new(),
            unlisted: BTreeSet::new(),
            index_damaged: false,
            corrected: false,
        }
    }

    /// List `item`, whose file is already written, before the others. One
    /// listed already is left as it is, with the pin it may have got since.
    pub fn push_front(&mut self, item: Item) {
        if self.entries.iter().all(|entry| entry.item.id != item.id) {
            self.entries.insert(0, Entry::new(item, Vec::new()));
        }
    }

    /// Count a copy of the listed item `id`, made at `now`: it moves to the
    /// front. Nothing changes when it is not listed.
    pub fn count_copy(&mut self, id: u64, now: u64) {
        move_to_front(&mut self.entries, |entry| entry.item.id == id, now);
    }

    /// Note that the listed item `id` was used at `now`: it moves to the front
    /// and counts no copy.
    pub fn note_use(&mut self, id: u64, now: u64) {
        if let Some(at) = self.entries.iter().position(|entry| entry.item.id == id) {
            self.entries[at].item.used = now;
            self.entries[..=at].rotate_right(1);
        }
    }

    /// Pin the listed item `id`, or take its pin away.
    pub fn pin(&mut self, id: u64, pinned: bool) {
        for entry in self.entries.iter_mut().filter(|entry| entry.item.id == id) {
            entry.item.pinned = pinned;
        }
    }

    /// Bring the times past `now`, noted under a clock that ran ahead, back to
    /// it.
    pub fn bring_back(&mut self, now: u64) {
        for entry in &mut self.entries {
            entry.item.used = entry.item.used.min(now);
            entry.item.copied = entry.item.copied.min(now);
        }
    }

    /// Delete the item `id`, whether it is listed or only has its file yet.
    pub fn delete(&mut self, id: u64) {
        self.entries.retain(|entry| entry.item.id != id);
        self.deleted.insert(id);
    }

    /// Put `entry` where its last use falls among the others.
    pub(super) fn insert_by_use(&mut self, entry: Entry) {
        let used = entry.item.used;
        let at = self.entries.iter().position(|other| other.item.used <= used).unwrap_or(self.entries.len());
        self.entries.insert(at, entry);
    }

    pub(super) fn ids(&self) -> BTreeSet<u64> {
        self.entries.iter().map(|entry| entry.item.id).collect()
    }

    /// The plain body of the index.
    pub(super) fn body(&self) -> Result<Vec<u8>, Malformed> {
        let mut out = Vec::new();
        if self.condition == StoreCondition::Rebuilt {
            push(&mut out, TAG_REBUILT, &[])?;
        }
        for id in &self.deleted {
            push(&mut out, TAG_DELETED, &id.to_le_bytes())?;
        }
        if let Some(Limits { max_items, max_age_days, max_total_bytes }) = self.applied {
            let value = [&max_items.to_le_bytes()[..], &max_age_days.to_le_bytes(), &max_total_bytes.to_le_bytes()].concat();
            push(&mut out, TAG_APPLIED, &value)?;
        }
        if let Some(ClockMarks { seen, before, right_for, moved }) = self.clock {
            push(&mut out, TAG_CLOCK, &[seen.to_le_bytes(), before.unwrap_or(0).to_le_bytes()].concat())?;
            if right_for > 0 || moved.is_some() {
                let (at, ran) = moved.map_or((0, 0), |moved| (moved.at, moved.ran));
                push(&mut out, TAG_CLOCK_RUN, &[right_for, at, ran].map(|number: u64| number.to_le_bytes()).concat())?;
            }
        }
        for (id, at) in &self.aside {
            push(&mut out, TAG_ASIDE, &[id.to_le_bytes(), at.to_le_bytes()].concat())?;
        }
        for entry in &self.entries {
            push(&mut out, TAG_ITEM, &encode(&entry.item, &entry.others)?)?;
        }
        for other in &self.others {
            push(&mut out, other.tag, &other.value)?;
        }
        Ok(out)
    }
}
