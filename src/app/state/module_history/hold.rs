//! The removal held for Undo, as data: what was taken and how, the 10 s it
//! waits (holding its count while the pointer rests on the toast), and what
//! writing it asks of the stores. Ending the hold, on its timer, on the
//! window's close, on the next removal or on the quit, hands back one
//! `Commit`, which the UI thread sends to the writers; an entry Remove
//! missing took whose file is no longer known missing is shown again rather
//! than purged. Files sent to the Recycle Bin are purged at once, beside the
//! hold, which they never end. A colour's removal names the pick it removes,
//! so a pick of it made since stays.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::ModuleHistoryApp;
use crate::app::module_history::{FeedItem, PurgeOrder, WriterCommand};
use crate::config::HexColour;
use crate::config::module_history::{EntryBody, EntryId, FileState, HistoryModule, PurgeScope};

/// How long a removal waits for Undo.
pub(super) const UNDO_TIME: Duration = Duration::from_secs(10);

/// How a removal was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum HoldKind {
    Remove,
    /// A Clear, which reaches past its entries in a store it empties.
    Clear,
    /// Remove missing, which purges only what is still missing at the end.
    Missing,
}

/// A removal waiting for Undo.
#[derive(Debug)]
pub(super) struct HistoryHold {
    /// What was taken, in the list's order.
    pub(super) items: Vec<FeedItem>,
    kind: HoldKind,
    left: Duration,
    /// When `left` was last counted down.
    since: Instant,
}

impl HistoryHold {
    pub(super) fn new(items: Vec<FeedItem>, kind: HoldKind, now: Instant) -> HistoryHold {
        HistoryHold { items, kind, left: UNDO_TIME, since: now }
    }

    /// Count down to `now`, unless the pointer is `resting` on the toast.
    /// Whether its time is up.
    pub(super) fn count(&mut self, now: Instant, resting: bool) -> bool {
        if !resting {
            self.left = self.left.saturating_sub(now.saturating_duration_since(self.since));
        }
        self.since = now;
        self.left.is_zero()
    }

    /// The share of its time left, from 1 down to 0.
    pub(super) fn share(&self) -> f32 {
        self.left.as_secs_f32() / UNDO_TIME.as_secs_f32()
    }
}

/// One store's purge: its module, the ids, and how far it reaches.
pub(super) type StorePurge = (HistoryModule, Vec<EntryId>, PurgeScope);

/// What writing a removal asks: one purge per store, and each colour, with
/// the instant of the pick it removes, out of the pick history.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Commit {
    pub(super) purges: Vec<StorePurge>,
    pub(super) colours: Vec<(HexColour, i64)>,
}

/// What writing `items` asks of the stores. A `clear` reaches everything of
/// a module that `left`, the list as it shows without them, no longer lists
/// any entry of.
pub(super) fn removal_plan(items: &[FeedItem], clear: bool, left: &[FeedItem]) -> Commit {
    let mut commit = Commit::default();
    for item in items {
        match item {
            FeedItem::Colour { colour, picked } => commit.colours.push((*colour, *picked)),
            FeedItem::Entry(entry) => {
                let module = entry.kind().module();
                match commit.purges.iter_mut().find(|(held, ..)| *held == module) {
                    Some((_, ids, _)) => ids.push(entry.id.clone()),
                    None => commit.purges.push((module, vec![entry.id.clone()], PurgeScope::Entries)),
                }
            }
        }
    }
    for (module, _, scope) in &mut commit.purges {
        let listed = left.iter().any(|item| matches!(item, FeedItem::Entry(entry) if entry.kind().module() == *module));
        if clear && !listed {
            *scope = PurgeScope::Everything;
        }
    }
    commit
}

/// Whether `item`, its file in `state`, is still missing: its file found
/// missing, or a recording that kept no file.
pub(super) fn still_missing(item: &FeedItem, state: Option<&FileState>) -> bool {
    match item {
        FeedItem::Entry(entry) if matches!(&entry.body, EntryBody::Recording(recording) if recording.file.is_none()) => true,
        FeedItem::Entry(_) => state == Some(&FileState::Missing),
        FeedItem::Colour { .. } => false,
    }
}

impl ModuleHistoryApp {
    /// The items of the list under `keys`, in the list's order.
    pub(super) fn items_of(&self, keys: &[u64]) -> Vec<FeedItem> {
        let listed = self.known.feed().cloned();
        listed.as_deref().unwrap_or_default().iter().filter(|item| keys.contains(&super::panel_rows::row_key(item))).cloned().collect()
    }

    /// Hold `items`, taken as `kind`, at `now`; the removal held before ends
    /// first, and what writing it asks is handed back.
    pub(super) fn hold_removal(&mut self, items: Vec<FeedItem>, kind: HoldKind, now: Instant) -> Option<Commit> {
        let before = self.end_hold();
        self.known.hold(&items);
        self.hold = Some(HistoryHold::new(items, kind, now));
        before
    }

    /// Put back what the held removal took. Whether there was one.
    pub(super) fn undo_hold(&mut self) -> bool {
        let Some(hold) = self.hold.take() else {
            return false;
        };
        self.known.put_back(&hold.items);
        true
    }

    /// A step of the timer at `now`: the hold ends once its time is up.
    pub(super) fn step_hold(&mut self, now: Instant, resting: bool) -> Option<Commit> {
        if self.hold.as_mut()?.count(now, resting) { self.end_hold() } else { None }
    }

    /// End the hold: what writing it asks. Its entries stay hidden until a
    /// list read without them comes; one Remove missing took whose file is
    /// no longer known missing shows again instead.
    pub(super) fn end_hold(&mut self) -> Option<Commit> {
        let hold = self.hold.take()?;
        let (written, back): (Vec<FeedItem>, Vec<FeedItem>) = match hold.kind {
            HoldKind::Missing => hold.items.into_iter().partition(|item| {
                let state = match item {
                    FeedItem::Entry(entry) => self.known.state_of(&entry.id),
                    FeedItem::Colour { .. } => None,
                };
                still_missing(item, state)
            }),
            HoldKind::Remove | HoldKind::Clear => (hold.items, Vec::new()),
        };
        if !back.is_empty() {
            self.known.put_back(&back);
        }
        let left = self.known.feed().cloned();
        let commit = removal_plan(&written, hold.kind == HoldKind::Clear, left.as_deref().unwrap_or_default());
        self.known.let_go(&written);
        Some(commit)
    }

    /// `items`, whose files went to the Recycle Bin, leave every view at
    /// once, with no Undo: what writing them asks. A held removal stays held.
    pub(super) fn purge_now(&mut self, items: &[FeedItem]) -> Commit {
        self.known.drop_now(items);
        removal_plan(items, false, &[])
    }

    /// The entries still held as the history drops go to the writer, which
    /// writes them within its stop. Colours stay: Hexpick's writer has gone.
    pub(super) fn commit_held_entries(&mut self) {
        let Some(commit) = self.end_hold() else {
            return;
        };
        for (module, ids, scope) in commit.purges {
            self.send(WriterCommand::Purge(PurgeOrder { module, ids, scope, reply: None }));
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Commit, HistoryHold, HoldKind, UNDO_TIME, removal_plan, still_missing};
    use crate::app::module_history::{FeedItem, entry_of_measure, entry_of_text};
    use crate::config::module_history::{EntryId, FileState, HistoryModule, PurgeScope};
    use crate::config::{HexColour, RulerMode};
    use std::time::{Duration, Instant};

    const NOON: i64 = 1_794_560_400;

    fn measure(counter: u16) -> FeedItem {
        FeedItem::Entry(entry_of_measure(EntryId::from_parts(NOON, 5, counter).expect("in range"), NOON, RulerMode::Box, (1, 1), "1"))
    }

    fn text(counter: u16) -> FeedItem {
        FeedItem::Entry(entry_of_text(EntryId::from_parts(NOON, 6, counter).expect("in range"), NOON, "a", false).0)
    }

    fn colour() -> FeedItem {
        FeedItem::Colour { colour: HexColour { red: 1, green: 2, blue: 3 }, picked: NOON }
    }

    #[test]
    fn the_hold_counts_ten_seconds_and_holds_its_count_while_the_pointer_rests_on_the_toast() {
        let start = Instant::now();
        let mut hold = HistoryHold::new(vec![measure(1)], HoldKind::Remove, start);
        assert!(!hold.count(start + Duration::from_secs(4), false));
        assert!(!hold.count(start + Duration::from_secs(30), true), "rested on: the count holds");
        assert!((hold.share() - 0.6).abs() < 0.01, "six of ten seconds left: {}", hold.share());
        assert!(!hold.count(start + Duration::from_secs(35), false), "five more counted");
        assert!(hold.count(start + Duration::from_secs(36), false), "the last one: its time is up");
        assert_eq!((hold.left, UNDO_TIME), (Duration::ZERO, Duration::from_secs(10)));
    }

    #[test]
    fn a_removal_purges_each_store_its_entries_and_takes_colours_out_of_the_pick_history_by_their_pick() {
        let Commit { purges, colours } = removal_plan(&[measure(1), text(2), colour(), measure(3)], false, &[]);
        assert_eq!(purges.len(), 2, "one purge per store");
        let span = purges.iter().find(|(module, ..)| *module == HistoryModule::Hexspan).expect("Hexspan's");
        assert_eq!((span.1.len(), span.2), (2, PurgeScope::Entries));
        assert_eq!(colours, [(HexColour { red: 1, green: 2, blue: 3 }, NOON)], "the pick it removes; favourites are another file");
    }

    #[test]
    fn a_clear_reaches_everything_of_a_store_only_when_nothing_of_it_is_left_listed() {
        let commit = removal_plan(&[measure(1), text(2)], true, &[measure(9)]);
        let scope = |module| commit.purges.iter().find(|(held, ..)| *held == module).map(|(_, _, scope)| *scope);
        assert_eq!(scope(HistoryModule::Hexspan), Some(PurgeScope::Entries), "an entry added since is still listed");
        assert_eq!(scope(HistoryModule::Hexsnap), Some(PurgeScope::Everything), "every entry of Hexsnap went");
        assert!(removal_plan(&[measure(1)], false, &[]).purges.iter().all(|(_, _, scope)| *scope == PurgeScope::Entries));
    }

    #[test]
    fn only_a_file_still_known_missing_counts_as_missing() {
        assert!(still_missing(&text(1), Some(&FileState::Missing)));
        for state in [None, Some(FileState::Present), Some(FileState::DriveAbsent)] {
            assert!(!still_missing(&text(1), state.as_ref()), "{state:?}");
        }
        assert!(!still_missing(&colour(), Some(&FileState::Missing)));
    }
}
