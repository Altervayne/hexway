//! What the store holds, as read: the listed items, newest first, and what
//! could not be read but is kept.

// -- Std Imports --
use std::collections::BTreeSet;

// -- Crate Imports --
use super::stored_item::encode;
use super::tagged::{Malformed, Record, push};
use crate::hexboard::Item;

/// The index record that holds one item.
pub(super) const TAG_ITEM: u16 = 1;
/// Present while a rebuilt list has not been acknowledged; its value is empty.
pub(super) const TAG_REBUILT: u16 = 2;
/// The id of a deleted item whose file is still there.
pub(super) const TAG_DELETED: u16 = 3;

/// How the store read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreCondition {
    /// There is no history yet.
    Empty,
    Read,
    /// The index was damaged, gone or older than the items, and some of the
    /// list comes from the items' own files: as first copied, so without
    /// their pins. It stays so in the index until `acknowledge`.
    Rebuilt,
    /// A newer Hexboard wrote it; what reads is listed and nothing is written.
    Newer,
    /// The key does not unwrap. The next write moves the store aside.
    KeyLost,
    /// The index or the key could not be read now.
    Unavailable,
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
    /// Files whose header does not open, that nothing lists.
    pub(super) unlisted: BTreeSet<u64>,
    /// Whether the index file itself did not read.
    pub(super) index_damaged: bool,
    /// Whether the list differs from the one the index holds.
    pub(super) corrected: bool,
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
            unread: 0,
            files_left: 0,
            others: Vec::new(),
            deleted: BTreeSet::new(),
            unlisted: BTreeSet::new(),
            index_damaged: false,
            corrected: false,
        }
    }

    /// List `item`, whose file is already written, before the others. A list
    /// rebuilt from the files may hold it already.
    pub fn push_front(&mut self, item: Item) {
        self.entries.retain(|entry| entry.item.id != item.id);
        self.entries.insert(0, Entry::new(item, Vec::new()));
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
        for entry in &self.entries {
            push(&mut out, TAG_ITEM, &encode(&entry.item, &entry.others)?)?;
        }
        for other in &self.others {
            push(&mut out, other.tag, &other.value)?;
        }
        Ok(out)
    }
}
