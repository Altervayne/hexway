//! The keeper's list and its index: the changes made in memory, the limits
//! applied after them, and the one write that follows. The clock's marks and
//! the limits last applied are written beside the list.

// -- Std Imports --
use std::fmt::Display;
use std::sync::Arc;
use std::time::Duration;

// -- Crate Imports --
use super::history_clock::{HistoryClock, Moment};
use super::history_keeper::HistoryKeeper;
use super::history_model::{HistoryModel, Standing};
use super::owed_changes::{Change, refresh_kinds, unless_locked};
use crate::config::{ClearLeft, StoreCondition, StoreError};
use crate::hexboard::{Item, Limits, Plan, plan_retention};

/// The index follows a change by this long, so a run of copies writes it once.
pub(super) const SAVE_DELAY: Duration = Duration::from_secs(2);
/// The wait before an index that was not written is tried again.
pub(super) const SAVE_RETRY: Duration = Duration::from_secs(30);
/// How many saves in a row are made for a deleted item's file alone, which
/// another program holds. Each later save still tries it.
const ERASE_TRIES: u32 = 10;

/// What a clear or a delete left on the disk, tried again with each save.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Erasing {
    /// The saves in a row that left files of deleted items behind.
    pub(super) saves: u32,
    /// What a clear left with the old list, until that is written over.
    pub(super) list: Option<ClearLeft>,
}

impl HistoryKeeper {
    /// Read the list again, with the changes it does not hold yet.
    pub(super) fn reload(&mut self, at: Moment) {
        let unread = self.contents.condition == StoreCondition::Unavailable;
        self.contents = self.store.load(at.utc);
        self.key_lost |= self.contents.condition == StoreCondition::KeyLost;
        refresh_kinds(&mut self.contents);
        // Another Hexway may have written its own meanwhile.
        if unread || self.contents.clock != self.marked {
            self.clock = HistoryClock::of(&self.contents, at);
        }
        self.applied = self.contents.applied;
        self.marked = self.contents.clock;
        self.owed.iter().for_each(|change| change.apply(&mut self.contents));
    }

    /// Whether the store can take a copy. One that could not be read is read
    /// again first, or an item it holds would be kept twice.
    pub(super) fn is_ready(&mut self, at: Moment) -> bool {
        if self.contents.condition == StoreCondition::Unavailable {
            self.reload(at);
        }
        if self.contents.condition == StoreCondition::Newer {
            self.say_not_written(&StoreError::Newer);
        }
        !matches!(self.contents.condition, StoreCondition::Newer | StoreCondition::Unavailable)
    }

    /// When a copy made at `now` was used. A clock behind would make it the
    /// longest unused, and the first to go.
    pub(super) fn used(&self, now: u64) -> u64 {
        self.contents.entries.iter().map(|entry| entry.item.used).fold(now, u64::max)
    }

    /// Bring the times noted under a clock that ran ahead back to `now`.
    pub(super) fn bring_back(&mut self, now: u64) {
        if self.contents.entries.iter().any(|entry| entry.item.used > now) {
            self.change(Change::BroughtBack(now));
        }
    }

    /// Take out what `limits` no longer allow, but for what waits.
    pub(super) fn apply_limits(&mut self, limits: Limits, now: u64) {
        let gone = self.judge(limits, now);
        gone.into_iter().for_each(|id| self.change(Change::Removed(id)));
    }

    /// The limits set are `limits` by now: the question follows them, whether
    /// anything is recorded or not, and nothing goes.
    pub(super) fn follow_limits(&mut self, limits: Limits, at: Moment) {
        self.clock.look(at, limits.max_age_days);
        self.judge(limits, at.utc);
        self.remodel();
    }

    /// Put to the person what only `limits` remove, and return what goes
    /// unasked. A rebuilt list has lost its pins, so nothing goes until the
    /// person was told. With no limits on record, those of now are taken for
    /// the ones in force.
    pub(super) fn judge(&mut self, limits: Limits, now: u64) -> Vec<u64> {
        (self.held, self.asked) = (0, None);
        if self.contents.condition == StoreCondition::Rebuilt {
            return Vec::new();
        }
        let plan = self.plan(limits, now);
        (self.held, self.about) = (plan.held, plan.asked);
        self.asked = (plan.held > 0).then_some(limits);
        self.applied = Some(plan.applied);
        plan.removals
    }

    /// What `limits` would remove from the list as it is.
    fn plan(&self, limits: Limits, now: u64) -> Plan {
        // A damaged item keeps the time it is set aside for.
        let whole: Vec<&Item> =
            self.contents.entries.iter().filter(|entry| !entry.damaged).map(|entry| &entry.item).collect();
        plan_retention(&whole, limits, self.applied.unwrap_or(limits), self.clock.is_right().then_some(now))
    }

    /// The person changed the list while some items wait for an answer: count
    /// them again.
    pub(super) fn recount(&mut self, now: u64) {
        if let Some(limits) = self.asked {
            let plan = self.plan(limits, now);
            (self.held, self.about) = (plan.held, plan.asked);
        }
    }

    pub(super) fn change(&mut self, change: Change) {
        change.apply(&mut self.contents);
        self.owed.push(change);
    }

    /// Write what the index does not hold at `at`, the running time a moved
    /// clock needs included.
    pub(super) fn settle(&mut self, at: Moment) {
        self.clock.note(at);
        self.save(at.utc);
    }

    /// Write the changes the index does not hold. One that is refused is kept,
    /// and tried again. Without the right to record, only those are: another
    /// Hexway may have it, and the limits and the clock's marks are then its.
    pub(super) fn save(&mut self, now: u64) {
        let recording = self.right.is_some();
        let counted = recording && self.clock.is_counting() && self.marked != Some(self.clock.marks());
        if self.owed.is_empty() && !counted && !self.is_erasing() {
            return;
        }
        let (store, owed) = (&mut self.store, &self.owed);
        let (applied, marks, trusted) = (self.applied, self.clock.marks(), self.clock.is_right());
        let saved = unless_locked(|| {
            store.save(now, |contents| {
                owed.iter().for_each(|change| change.apply(contents));
                refresh_kinds(contents);
                if recording {
                    contents.applied = applied;
                    contents.clock = Some(marks);
                    contents.drop_damage = trusted;
                }
            })
        });
        match saved {
            Ok(contents) => {
                self.erasing = Erasing { saves: if contents.files_left > 0 { self.erasing.saves + 1 } else { 0 }, list: None };
                self.contents = contents;
                self.owed.clear();
                if recording {
                    self.marked = Some(marks);
                }
                (self.troubled, self.unsaved) = (false, false);
                self.remodel();
            }
            Err(error) => self.say_not_written(&error),
        }
    }

    /// When the index is due to be written, `None` when it holds everything.
    pub(super) fn save_in(&self) -> Option<Duration> {
        match self.owed.is_empty() {
            false if self.troubled => Some(SAVE_RETRY),
            false => Some(SAVE_DELAY),
            true => self.is_erasing().then_some(SAVE_RETRY),
        }
    }

    /// Whether a deleted item's file or a cleared list is still there and
    /// tried again.
    fn is_erasing(&self) -> bool {
        self.erasing.list.is_some() || self.contents.files_left > 0 && self.erasing.saves < ERASE_TRIES
    }

    pub(super) fn remodel(&mut self) {
        let standing = Standing {
            held: self.held,
            about: self.about,
            in_force: self.applied,
            in_use: self.contents.files_left > 0,
            list_left: matches!(self.erasing.list, Some(ClearLeft::List | ClearLeft::ListAndKey)),
            unsaved: self.unsaved,
            key_lost: self.key_lost,
        };
        self.model = Arc::new(HistoryModel::following(Some(&self.model), &self.contents, standing));
    }

    pub(super) fn say_not_written(&mut self, reason: &dyn Display) {
        self.say(&format!("hexway: the clipboard history is not written now: {reason}"));
        if !std::mem::replace(&mut self.unsaved, true) {
            self.remodel();
        }
    }

    /// Say `line`, why nothing is written, once until something is.
    pub(super) fn say(&mut self, line: &str) {
        if !std::mem::replace(&mut self.troubled, true) {
            eprintln!("{line}");
        }
    }
}
