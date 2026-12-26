//! The changes the history's index does not hold yet, applied to the list as
//! the store reads it at the write, and the tries a write is given.

// -- Std Imports --
use std::thread;
use std::time::Duration;

// -- Crate Imports --
use super::copy_reader::is_colour;
use crate::config::{Contents, StoreCondition, StoreError};
use crate::hexboard::{CLASSIFIER, Item, reclassify};

/// The tries for the store's lock while another process writes, and the pause
/// between them.
const LOCK_TRIES: u32 = 5;
const LOCK_PAUSE: Duration = Duration::from_millis(50);

pub(super) enum Change {
    Added(Item),
    Copied { id: u64, at: u64 },
    /// Captured again as it was, which pasting it also gives: no other copy.
    Used { id: u64, at: u64 },
    /// The clock is right again: no time is past this one.
    BroughtBack(u64),
    /// Taken out by a limit.
    Removed(u64),
    /// Gone whatever the list reads as: the person deleted it, or it was
    /// written though it was not to be kept.
    Deleted(u64),
    Pinned { id: u64, on: bool },
}

impl Change {
    pub(super) fn apply(&self, contents: &mut Contents) {
        match self {
            Change::Added(item) => contents.push_front(item.clone()),
            Change::Copied { id, at } => contents.count_copy(*id, *at),
            Change::Used { id, at } => contents.note_use(*id, *at),
            Change::BroughtBack(now) => contents.bring_back(*now),
            // The list may read as rebuilt since the limits were applied, and
            // then the item may have been a pinned one.
            Change::Removed(_) if contents.condition == StoreCondition::Rebuilt => {}
            Change::Pinned { id, on } => contents.pin(*id, *on),
            Change::Removed(id) | Change::Deleted(id) => contents.delete(*id),
        }
    }
}

/// Derive the kinds again when older rules, or none, gave them.
pub(super) fn refresh_kinds(contents: &mut Contents) {
    if contents.classifier < CLASSIFIER {
        for entry in &mut contents.entries {
            entry.item.kind = reclassify(entry.item.kind, &entry.item.head, is_colour);
        }
        contents.classifier = CLASSIFIER;
    }
}

/// Run `write`, again while another process holds the store's lock.
pub(super) fn unless_locked<T>(mut write: impl FnMut() -> Result<T, StoreError>) -> Result<T, StoreError> {
    let mut tried = 1;
    loop {
        match write() {
            Err(StoreError::Locked(refused)) if refused.is_held() && tried < LOCK_TRIES => {
                tried += 1;
                thread::sleep(LOCK_PAUSE);
            }
            done => return done,
        }
    }
}
