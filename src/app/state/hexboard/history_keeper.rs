//! What is kept of the captured copies, on the store's worker. A copy the
//! rules allow by then is read, told apart from the ones held, sealed into a
//! file of its own, and listed in memory; the index follows later in one write
//! (`keeper_index`), which the worker's owner asks for. Nothing is kept
//! without the right to record, which one Hexway of a person holds at a time,
//! and nothing here says what was copied.

// -- Std Imports --
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

// -- Crate Imports --
use super::copy_reader::{NewItem, is_image, is_markup, read_copy, tagged};
use super::copy_writer::{NotReady, Unsealed, write_copy};
use super::history_clock::{HistoryClock, Moment};
use super::history_model::{HistoryModel, Standing};
use super::keeper_index::Erasing;
use super::owed_changes::{Change, refresh_kinds, unless_locked};
use super::person_acts::LeftCopy;
use crate::config::{ClockMarks, Contents, HistoryStore, StoreCondition, WatcherLock};
use crate::hexboard::{AskedLimits, Item, Limits, Repeats};
use crate::platform::{Capture, CapturedFormat, WatchRules};

/// What stays free on the disk past the item written.
const FREE_RESERVE: u64 = 256 * 1024 * 1024;

/// The rules in force, asked before each copy is read, before it is written and
/// after; `None` when it is not kept.
pub(super) type RulesNow<'a> = &'a dyn Fn() -> Option<Arc<WatchRules>>;

/// How a batch of captures is kept.
pub(super) struct Terms<'a> {
    pub(super) rules: RulesNow<'a>,
    pub(super) limits: Limits,
    pub(super) at: Moment,
    /// Once set, each change is written at once: the process may end at any
    /// moment.
    pub(super) hurry: &'a AtomicBool,
}

pub(super) struct HistoryKeeper {
    folder: PathBuf,
    pub(super) store: HistoryStore,
    /// The bytes free on the disk a folder is on, when known.
    free_space: fn(&Path) -> Option<u64>,
    pub(super) right: Option<WatcherLock>,
    /// The list as it is once `owed` is written.
    pub(super) contents: Contents,
    pub(super) owed: Vec<Change>,
    pub(super) clock: HistoryClock,
    /// The clock's marks as the index holds them.
    pub(super) marked: Option<ClockMarks>,
    /// The limits in force since the last time some were applied.
    pub(super) applied: Option<Limits>,
    repeats: Repeats,
    /// The item of the last capture; `None` when it was not kept.
    last: Option<u64>,
    /// The items unsealed for the clipboard in this run.
    given: HashSet<u64>,
    pub(super) held: usize,
    /// The limits those held wait for.
    pub(super) about: AskedLimits,
    /// The limits the person is asked about, while some wait.
    pub(super) asked: Option<Limits>,
    /// A store that does not write was said; it is once until it does.
    pub(super) troubled: bool,
    /// The last write did not go, and the person is to know.
    pub(super) unsaved: bool,
    pub(super) erasing: Erasing,
    /// The history before this one could not be opened, and the person was not
    /// told yet.
    pub(super) key_lost: bool,
    /// The last copy left out for its size.
    pub(super) too_large: Option<LeftCopy>,
    pub(super) model: Arc<HistoryModel>,
}

impl HistoryKeeper {
    /// Read the list of the store in `folder`. Nothing is written.
    pub(super) fn open(
        folder: PathBuf,
        mut store: HistoryStore,
        free_space: fn(&Path) -> Option<u64>,
        at: Moment,
    ) -> HistoryKeeper {
        let mut contents = store.load(at.utc);
        refresh_kinds(&mut contents);
        let key_lost = contents.condition == StoreCondition::KeyLost;
        let in_use = contents.files_left > 0;
        let standing = Standing { in_force: contents.applied, key_lost, in_use, ..Standing::default() };
        HistoryKeeper {
            folder,
            store,
            free_space,
            right: None,
            clock: HistoryClock::of(&contents, at),
            applied: contents.applied,
            marked: contents.clock,
            model: Arc::new(HistoryModel::following(None, &contents, standing)),
            contents,
            owed: Vec::new(),
            repeats: Repeats::default(),
            last: None,
            given: HashSet::new(),
            held: 0,
            about: AskedLimits::default(),
            asked: None,
            troubled: false,
            unsaved: false,
            erasing: Erasing::default(),
            key_lost,
            too_large: None,
        }
    }

    pub(super) fn model(&self) -> Arc<HistoryModel> {
        Arc::clone(&self.model)
    }

    /// Take the right to record, or say that another Hexway has it. The list
    /// is read again with it: the one that had it may have added to it, and a
    /// crash may have left a copy unlisted. Returns whether it is held.
    pub(super) fn take_right(&mut self, at: Moment) -> bool {
        if self.right.is_none() {
            match WatcherLock::take(&self.folder) {
                Ok(right) => {
                    self.right = Some(right);
                    (self.troubled, self.unsaved) = (false, false);
                    self.store.set_alone(true);
                    self.reload(at);
                    self.remodel();
                }
                Err(refused) if refused.is_held() => self.say("hexway: the clipboard history is recorded by another Hexway"),
                Err(refused) => self.say_not_written(&refused),
            }
        }
        self.right.is_some()
    }

    /// Recording stopped: write what is owed, give the right up, and take the
    /// next copy for a new one whatever it holds.
    pub(super) fn rest(&mut self, at: Moment) {
        self.settle(at);
        self.store.set_alone(false);
        self.right = None;
        self.forget();
    }

    /// Keep `captures`, oldest first.
    pub(super) fn ingest(&mut self, captures: Vec<Capture>, terms: &Terms<'_>) {
        let now = terms.at.utc;
        if self.right.is_some() && self.clock.look(terms.at, terms.limits.max_age_days) {
            self.bring_back(now);
        }
        for capture in captures {
            if terms.hurry.load(Ordering::SeqCst) {
                self.save(now);
            }
            if self.take(capture, terms) {
                self.apply_limits(terms.limits, now);
            }
        }
        if terms.hurry.load(Ordering::SeqCst) {
            self.save(now);
        }
        self.remodel();
    }

    /// Keep one copy. Returns whether the list changed.
    fn take(&mut self, capture: Capture, terms: &Terms<'_>) -> bool {
        // An item of this history put back is no copy to keep, though it was
        // deleted since. A name this history does not know says nothing.
        let nothing_else = capture.formats.is_empty() && capture.too_large.is_empty();
        let known = |id: &u64| nothing_else || self.is_listed(*id) || self.given.contains(id);
        if let Some(id) = capture.written_back.filter(known) {
            return self.note_use(id, terms.at.utc);
        }
        // Left out before it counts as the last one seen: what the rest of it
        // holds may be the next copy, whole.
        let Some((capture, most_bytes)) = self.admitted(capture, terms) else {
            self.forget();
            return false;
        };
        let repeats = self.repeats.repeats(capture.formats.iter().map(tagged));
        let listed = self.last.filter(|last| self.is_listed(*last));
        if let (true, Some(id)) = (repeats, listed) {
            self.change(Change::Used { id, at: self.used(terms.at.utc) });
            return true;
        }
        self.last = self.keep(capture, most_bytes, terms);
        if self.last.is_none() {
            self.repeats.forget();
        }
        self.last.is_some()
    }

    /// What may be kept of `capture` now, and the most bytes of an item. One
    /// whose main content is too large is left out whole; one whose markup is
    /// keeps its text.
    fn admitted(&mut self, capture: Capture, terms: &Terms<'_>) -> Option<(Capture, u64)> {
        if self.right.is_none() || !self.is_ready(terms.at) {
            return None;
        }
        let rules = (terms.rules)()?;
        let mut capture = capture.allowed_by(&rules)?;
        if !capture.too_large.iter().all(|format| is_markup(*format)) {
            self.too_large = Some(LeftCopy { bytes: capture.largest_left as u64, sequence: capture.sequence });
            return None;
        }
        if !capture.too_large.is_empty() {
            // An image beside a text with markup is a picture of that text.
            capture.formats.retain(|read| !is_image(read.format));
        }
        Some((capture, rules.most_item_bytes as u64))
    }

    /// List `capture`, and return its item: the one held that it repeats, or a
    /// new one. `None` when it is not kept.
    fn keep(&mut self, mut capture: Capture, most_bytes: u64, terms: &Terms<'_>) -> Option<u64> {
        let (now, used, mark) = (terms.at.utc, self.used(terms.at.utc), capture.mark());
        let allowed = || (terms.rules)().is_some_and(|rules| mark.is_allowed_by(&rules));
        let formats: Vec<CapturedFormat> = std::mem::take(&mut capture.formats);
        let copy = read_copy(formats, most_bytes)?;
        // A damaged item gives nothing back, so its copy is kept anew.
        let held = self.contents.entries.iter().find(|entry| !entry.damaged && entry.item.key == copy.key);
        if let Some(id) = held.map(|entry| entry.item.id) {
            return allowed().then(|| {
                self.change(Change::Copied { id, at: used });
                id
            });
        }
        let NewItem { item, thumbnail, formats } = copy.into_item(capture.source.as_deref(), now)?;
        if item.bytes > most_bytes {
            self.too_large = Some(LeftCopy { bytes: item.bytes, sequence: capture.sequence });
            return None;
        }
        let needed = item.bytes + thumbnail.as_ref().map_or(0, |bytes| bytes.len() as u64) + FREE_RESERVE;
        if (self.free_space)(&self.folder).is_some_and(|free| free < needed) {
            self.say("hexway: a copy is not kept in the clipboard history: the disk is almost full");
            self.unsaved = true;
            return None;
        }
        let item = Item { used, ..item };
        let mut add = || self.store.add_blob(item.clone(), thumbnail.as_deref(), &formats, now).map(Some);
        match unless_locked(|| if allowed() { add() } else { Ok(None) }) {
            Ok(None) => None,
            Ok(Some(item)) if allowed() => {
                let id = item.id;
                self.change(Change::Added(item));
                Some(id)
            }
            // A pause or an exclusion came while it was written.
            Ok(Some(item)) => {
                self.change(Change::Deleted(item.id));
                self.save(now);
                None
            }
            Err(error) => {
                self.say_not_written(&error);
                None
            }
        }
    }

    /// The content of the listed item `id` for the clipboard, or its text
    /// alone when `plain`.
    pub(super) fn unseal(&mut self, id: u64, plain: bool) -> Result<Unsealed, NotReady> {
        if !self.is_listed(id) {
            return Err(NotReady::NotListed);
        }
        let unsealed = write_copy(self.store.read_body(id).map_err(NotReady::Sealed)?, plain)?;
        self.given.insert(id);
        Ok(unsealed)
    }

    /// The item `id` was put back on the clipboard: it moves to the front. One
    /// deleted or trimmed meanwhile stays away. Returns whether the list
    /// changed.
    pub(super) fn note_use(&mut self, id: u64, now: u64) -> bool {
        // The clipboard holds something else since the last copy.
        self.forget();
        let listed = self.is_listed(id);
        if listed {
            self.change(Change::Used { id, at: self.used(now) });
        }
        listed
    }

    pub(super) fn is_listed(&self, id: u64) -> bool {
        self.contents.entries.iter().any(|entry| entry.item.id == id)
    }

    pub(super) fn forget(&mut self) {
        self.repeats.forget();
        self.last = None;
    }
}
