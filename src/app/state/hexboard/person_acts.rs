//! What the person does to the history from the panel, on the store's worker:
//! pinning within the pins' own limits, deleting, clearing and answering a note
//! of the head. What an item opens is found in `locate`. What is erased is erased from
//! the disk at once, not at the index's next write; a file another program
//! holds is tried again (`keeper_index`).

// -- Crate Imports --
use super::history_keeper::HistoryKeeper;
use super::keeper_index::Erasing;
use super::owed_changes::{Change, refresh_kinds, unless_locked};
use crate::config::{ClearLeft, Contents, HistoryStore, StoreCondition, StoreError};
use crate::hexboard::{Limits, check_pin};

/// A copy left out for its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LeftCopy {
    pub(super) bytes: u64,
    /// The clipboard's sequence number with it there.
    pub(super) sequence: u32,
}

/// One act. Its `Debug` form names no app.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum PersonAct {
    Pin { id: u64, on: bool },
    /// Delete the item, unless it was copied again since it had `copies`.
    Delete { id: u64, copies: u32 },
    /// Delete every item copied from this program, pinned or not.
    DeleteFrom(String),
    /// Delete every item, the pinned ones only when `pinned`.
    Clear { pinned: bool },
    /// Delete everything and start a new key.
    ClearEverything,
    /// The person was told how the store read.
    Told,
    /// The limits, as set by now, take out the items that waited for the
    /// person.
    Agree(Limits),
    /// They stay: the limits before are in force again.
    Refuse,
    /// Find what the item opens, or the folder it is shown in.
    Locate { id: u64, folder: bool },
}

/// What an act came to, when the person is to hear of it.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum ActOutcome {
    PinRefused,
    /// Cleared; files another program holds are left, and tried again.
    Cleared { left: bool },
    /// Erased but for this.
    ClearedInPart(ClearLeft),
    /// Nothing was erased.
    NotCleared,
    /// The pins may be lost, and the person has not answered that yet.
    NotTold,
    /// What to open, or the path to show in its folder.
    Located { target: String, folder: bool },
    /// None of its files is there, or it could not be read.
    NotLocated,
    /// Its file may run something, and is not opened from here.
    Runs,
}

impl HistoryKeeper {
    /// Do `act` at `now`.
    pub(super) fn act(&mut self, act: PersonAct, now: u64) -> Option<ActOutcome> {
        let outcome = match act {
            PersonAct::Pin { id, on } => self.pin(id, on),
            PersonAct::Delete { id, copies } => {
                self.delete(now, |item| item.id == id && item.copies == copies);
                None
            }
            PersonAct::DeleteFrom(program) => {
                let program = program.to_lowercase();
                self.delete(now, |item| item.source.as_ref().is_some_and(|source| source.to_lowercase() == program));
                None
            }
            PersonAct::Clear { pinned: true } => Some(self.clear(now, HistoryStore::clear_items)),
            PersonAct::Clear { pinned: false } => Some(self.clear(now, HistoryStore::clear_unpinned)),
            PersonAct::ClearEverything => {
                // Nothing that is still owed is there to be written any more,
                // unless nothing goes.
                let owed = std::mem::take(&mut self.owed);
                let outcome = self.clear(now, |store, _| store.clear_everything());
                if outcome == ActOutcome::NotCleared {
                    self.owed = owed;
                }
                Some(outcome)
            }
            PersonAct::Told => {
                self.note_told(now);
                None
            }
            PersonAct::Agree(limits) => {
                self.judge(limits, now);
                if self.held > 0 {
                    self.applied = Some(limits);
                    self.apply_limits(limits, now);
                    self.save(now);
                }
                None
            }
            PersonAct::Refuse => {
                (self.held, self.asked) = (0, None);
                None
            }
            PersonAct::Locate { id, folder } => return Some(self.locate(id, folder)),
        };
        self.recount(now);
        self.remodel();
        outcome
    }

    fn pin(&mut self, id: u64, on: bool) -> Option<ActOutcome> {
        let items: Vec<_> = self.contents.entries.iter().map(|entry| &entry.item).collect();
        let item = items.iter().find(|item| item.id == id && item.pinned != on)?;
        if on && check_pin(&items, item).is_err() {
            return Some(ActOutcome::PinRefused);
        }
        self.change(Change::Pinned { id, on });
        None
    }

    fn delete(&mut self, now: u64, goes: impl Fn(&crate::hexboard::Item) -> bool) {
        let gone: Vec<u64> = self.contents.entries.iter().map(|entry| &entry.item).filter(|item| goes(item)).map(|item| item.id).collect();
        if gone.is_empty() {
            return;
        }
        gone.into_iter().for_each(|id| self.change(Change::Deleted(id)));
        // The same content copied next is a new copy.
        self.forget();
        self.save(now);
    }

    /// Clear the store with `clear`, a pin made a moment ago written first.
    fn clear(&mut self, now: u64, mut clear: impl FnMut(&mut HistoryStore, u64) -> Result<Contents, StoreError>) -> ActOutcome {
        self.save(now);
        if !self.owed.is_empty() {
            return ActOutcome::NotCleared;
        }
        match unless_locked(|| clear(&mut self.store, now)) {
            Ok(contents) => {
                let left = contents.files_left > 0;
                self.adopt(contents);
                self.forget();
                (self.held, self.asked, self.key_lost, self.erasing) = (0, None, false, Erasing::default());
                ActOutcome::Cleared { left }
            }
            Err(StoreError::NotAcknowledged) => ActOutcome::NotTold,
            Err(StoreError::ClearedInPart(left)) => {
                let contents = self.store.load(now);
                self.adopt(contents);
                self.forget();
                (self.held, self.asked) = (0, None);
                // An old list still names what went.
                self.erasing = Erasing { saves: 0, list: Some(left).filter(|left| *left != ClearLeft::Key) };
                ActOutcome::ClearedInPart(left)
            }
            Err(error) => {
                eprintln!("hexway: the clipboard history is not cleared: {error}");
                ActOutcome::NotCleared
            }
        }
    }

    /// The person was told that the pins may be lost, or that the history
    /// before could not be opened. A store whose key is lost is set aside here
    /// when no copy did that yet.
    fn note_told(&mut self, now: u64) {
        self.save(now);
        if matches!(self.contents.condition, StoreCondition::Rebuilt | StoreCondition::KeyLost) {
            match unless_locked(|| self.store.acknowledge(now)) {
                Ok(contents) => self.adopt(contents),
                Err(error) => return self.say_not_written(&error),
            }
        }
        self.key_lost = false;
    }

    /// Take the list a write gave, with what is still owed on it.
    fn adopt(&mut self, contents: Contents) {
        self.contents = contents;
        refresh_kinds(&mut self.contents);
        self.marked = self.contents.clock;
        self.owed.iter().for_each(|change| change.apply(&mut self.contents));
    }
}
