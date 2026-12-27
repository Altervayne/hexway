//! The modules' history as the UI thread knows it from the reader's
//! answers: the newest whole list, the state of each file checked (kept
//! until it is checked again, so a row scrolled back into view does not
//! flicker), and the space the clipboard-only images take. A file newly
//! found missing or changed is handed back once, for its thumbnails to be
//! deleted. What the person removed is hidden from the list every view
//! shows: while it is held for Undo, whatever the stores still say, and once
//! handed to be written, until a list read without it comes, so a re-read
//! that races the write never brings it back. The entries of a module that is
//! not added are left out of it too, and of the dot that goes by it.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::feed::{FeedItem, with_picks};
use super::reader::ReadAnswer;
use crate::config::module_history::{EntryBody, EntryId, FileState, HistoryEntry};
use crate::config::{HexColour, ModuleSet};

/// How many picks made here wait for the list to hold them.
const PICKS_KEPT: usize = 16;

/// What the answers so far said.
#[derive(Debug, Default)]
pub(in crate::app) struct KnownHistory {
    /// The whole list as last read, and the same without what is hidden.
    read: Option<Arc<[FeedItem]>>,
    feed: Option<Arc<[FeedItem]>>,
    /// The list as the reader last gave it, before any pick made here.
    answered: Option<Arc<[FeedItem]>>,
    /// The modules not added: their entries are in no view, and stay in
    /// their stores.
    not_added: ModuleSet,
    /// Removed and held for Undo.
    held: Vec<FeedItem>,
    /// Removed and handed to be written, until a list no longer holds them.
    gone: Vec<FeedItem>,
    /// Colours picked here that no list read holds yet, each with its
    /// instant, one to a colour.
    picks: Vec<(HexColour, i64)>,
    states: Vec<(EntryId, FileState)>,
    /// The clipboard-only images whose older thumbnails were handed back
    /// this run, once each.
    swept: Vec<EntryId>,
    /// The entries checked whose file is on a fixed disk, the only kind
    /// whose Recycle Bin is sure.
    fixed: Vec<EntryId>,
    payload_bytes: u64,
    /// An answer has said what the clipboard-only images take.
    space_read: bool,
    /// Counts the answers and removals that changed the list or a file's
    /// state.
    revision: u64,
}

impl KnownHistory {
    /// List nothing of the modules `not_added`.
    pub(in crate::app) fn leave_out(&mut self, not_added: ModuleSet) {
        self.not_added = not_added;
        self.show_again();
    }

    /// The modules left out.
    pub(in crate::app) fn not_added(&self) -> ModuleSet {
        self.not_added
    }

    /// How many answers changed what the rows show: the list, or the state
    /// of a file.
    pub(in crate::app) fn revision(&self) -> u64 {
        self.revision
    }

    /// Take in `answer`; the entries whose file it found missing or changed,
    /// not known so before, and those an edit raised the thumbnail of, at
    /// their first check, with that state: what the state burns of their
    /// thumbnails goes. A clipboard-only image an edit raised, whose file is
    /// never checked, is handed back as present the first time it is listed.
    pub(in crate::app) fn take(&mut self, answer: ReadAnswer) -> Vec<(EntryId, FileState)> {
        // A pick the list holds is let go; the others are still on their way to the file.
        let feed = answer.feed.map(|feed| {
            let held = |colour: &HexColour, at: i64| feed.iter().any(|item| matches!(item, FeedItem::Colour { colour: kept, picked } if kept == colour && *picked >= at));
            self.picks.retain(|(colour, at)| !held(colour, *at));
            self.answered = Some(Arc::clone(&feed));
            with_picks(Arc::clone(&feed), &self.picks)
        });
        let moved = feed.as_deref().is_some_and(|feed| self.read.as_deref() != Some(feed))
            || answer.states.iter().any(|(id, state)| self.state_of(id) != Some(state));
        if moved {
            self.revision += 1;
        }
        let mut gone = Vec::new();
        if let Some(feed) = feed {
            let listed = |id: &EntryId| feed.iter().any(|item| matches!(item, FeedItem::Entry(entry) if entry.id == *id));
            self.states.retain(|(id, _)| listed(id));
            self.swept.retain(|id| listed(id));
            gone.extend(raised_kept(&feed, &mut self.swept));
            self.fixed.retain(|id| listed(id));
            self.gone.retain(|item| feed.iter().any(|listed| listed.is_same(item)));
            self.read = Some(feed);
            self.show();
        }
        let checked: Vec<&EntryId> = answer.states.iter().map(|(id, _)| id).collect();
        self.fixed.retain(|id| !checked.contains(&id));
        self.fixed.extend(answer.fixed);
        for (id, state) in answer.states {
            let raised = self.thumb_rev(&id) > 0;
            let known = self.states.iter_mut().find(|(known, _)| *known == id);
            let burns = matches!(state, FileState::Missing | FileState::Changed { .. });
            let same = known.as_ref().is_some_and(|was| std::mem::discriminant(&was.1) == std::mem::discriminant(&state));
            if (burns && !same) || (raised && known.is_none()) {
                gone.push((id.clone(), state.clone()));
            }
            match known {
                Some(known) => known.1 = state,
                None => self.states.push((id, state)),
            }
        }
        self.payload_bytes = answer.payload_bytes;
        self.space_read = true;
        gone
    }

    /// The whole history, newest first, without what the person removed;
    /// `None` before the first answer.
    pub(in crate::app) fn feed(&self) -> Option<&Arc<[FeedItem]>> {
        self.feed.as_ref()
    }

    /// `colour` was picked here at `at` (seconds since 1970 UTC), before the
    /// history file holds it: it is listed first, in place of its older
    /// pick, until a list read holds it.
    pub(in crate::app) fn note_pick(&mut self, colour: HexColour, at: i64) {
        self.picks.retain(|(held, _)| *held != colour);
        self.picks.push((colour, at));
        let extra = self.picks.len().saturating_sub(PICKS_KEPT);
        self.picks.drain(..extra);
        self.lay_picks();
    }

    /// The picks made here will never reach the file (the writer refused
    /// them or stopped): they leave the list.
    pub(in crate::app) fn forget_picks(&mut self) {
        if !std::mem::take(&mut self.picks).is_empty() {
            self.lay_picks();
        }
    }

    /// The list as last read with the picks made here over it.
    fn lay_picks(&mut self) {
        if let Some(base) = self.answered.clone() {
            self.read = Some(with_picks(base, &self.picks));
            self.show_again();
        }
    }

    /// Hide `items`, removed and held for Undo.
    pub(in crate::app) fn hold(&mut self, items: &[FeedItem]) {
        self.held.extend(items.iter().cloned());
        self.show_again();
    }

    /// Show again what Undo put back.
    pub(in crate::app) fn put_back(&mut self, items: &[FeedItem]) {
        self.held.retain(|held| !items.iter().any(|item| item.is_same(held)));
        self.show_again();
    }

    /// `items`, held until now, are handed to be written: they stay hidden
    /// until a list read without them comes.
    pub(in crate::app) fn let_go(&mut self, items: &[FeedItem]) {
        self.held.retain(|held| !items.iter().any(|item| item.is_same(held)));
        self.gone.extend(items.iter().cloned());
    }

    /// `items` leave every view at once, written without a hold: hidden until
    /// a list read without them comes.
    pub(in crate::app) fn drop_now(&mut self, items: &[FeedItem]) {
        self.gone.extend(items.iter().cloned());
        self.show_again();
    }

    /// The entries with `ids` were kept by their store after all: they show
    /// again.
    pub(in crate::app) fn kept(&mut self, ids: &[EntryId]) {
        self.gone.retain(|item| !matches!(item, FeedItem::Entry(entry) if ids.contains(&entry.id)));
        self.show_again();
    }

    /// The list without what is hidden or left out, and a new revision for
    /// the views.
    fn show_again(&mut self) {
        self.show();
        self.revision += 1;
    }

    fn show(&mut self) {
        let left_out = |item: &FeedItem| self.not_added.has(item.module());
        let hidden = |item: &FeedItem| left_out(item) || self.held.iter().chain(&self.gone).any(|hidden| hidden.is_same(item));
        self.feed = self.read.as_ref().map(|read| match self.held.is_empty() && self.gone.is_empty() && !read.iter().any(left_out) {
            true => Arc::clone(read),
            false => read.iter().filter(|item| !hidden(item)).cloned().collect(),
        });
    }

    /// Entry `id` as the newest list holds it, hidden or not.
    pub(in crate::app) fn entry(&self, id: &EntryId) -> Option<&HistoryEntry> {
        self.read.as_deref()?.iter().find_map(|item| match item {
            FeedItem::Entry(entry) if entry.id == *id => Some(entry),
            _ => None,
        })
    }

    /// Entry `id`'s thumbnail revision as last read: 0 for an entry that
    /// keeps none, or one not listed.
    pub(in crate::app) fn thumb_rev(&self, id: &EntryId) -> u32 {
        match self.entry(id).map(|entry| &entry.body) {
            Some(EntryBody::Screenshot(shot)) => shot.thumb_rev,
            Some(EntryBody::Recording(recording)) => recording.thumb_rev,
            Some(EntryBody::Text(_) | EntryBody::Measure(_)) | None => 0,
        }
    }

    /// The state of entry `id`'s file, once checked.
    pub(in crate::app) fn state_of(&self, id: &EntryId) -> Option<&FileState> {
        self.states.iter().find(|(known, _)| known == id).map(|(_, state)| state)
    }

    /// Whether entry `id`'s file was last checked on a fixed disk.
    pub(in crate::app) fn on_fixed_drive(&self, id: &EntryId) -> bool {
        self.fixed.contains(id)
    }

    /// The bytes the clipboard-only images take.
    pub(in crate::app) fn payload_bytes(&self) -> u64 {
        self.payload_bytes
    }

    /// The bytes and the count of the clipboard-only images, as the last
    /// answer found them; `None` before any answer.
    pub(in crate::app) fn clipboard_space(&self) -> Option<(u64, usize)> {
        let items = self.read.as_deref().filter(|_| self.space_read)?;
        let images = items.iter().filter(|item| matches!(item, FeedItem::Entry(entry) if entry.kept_payload_bytes().is_some())).count();
        Some((self.payload_bytes(), images))
    }
}

/// The clipboard-only images in `feed` an edit raised the thumbnail of,
/// not in `swept`, as present: each is added to `swept`.
fn raised_kept(feed: &[FeedItem], swept: &mut Vec<EntryId>) -> Vec<(EntryId, FileState)> {
    let raised = feed.iter().filter_map(|item| match item {
        FeedItem::Entry(HistoryEntry { id, body: EntryBody::Screenshot(shot), .. }) if shot.file.is_none() && shot.thumb_rev > 0 => Some(id),
        _ => None,
    });
    let fresh: Vec<EntryId> = raised.filter(|id| !swept.contains(id)).cloned().collect();
    swept.extend(fresh.iter().cloned());
    fresh.into_iter().map(|id| (id, FileState::Present)).collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::KnownHistory;
    use crate::app::module_history::entries::entry_of_measure;
    use crate::app::module_history::feed::FeedItem;
    use crate::app::module_history::reader::ReadAnswer;
    use crate::config::module_history::{EntryId, FileState};
    use crate::config::{HexColour, Module, ModuleSet, RulerMode};
    use std::path::PathBuf;
    use std::sync::Arc;

    const NOON: i64 = 1_794_560_400;

    fn id(counter: u16) -> EntryId {
        EntryId::from_parts(NOON, 5, counter).expect("in range")
    }

    fn answer(feed: Option<Vec<EntryId>>, states: Vec<(EntryId, FileState)>, payload_bytes: u64) -> ReadAnswer {
        let feed = feed.map(|ids| {
            ids.into_iter().map(|id| FeedItem::Entry(entry_of_measure(id, NOON, RulerMode::Box, (1, 1), "1"))).collect::<Arc<[FeedItem]>>()
        });
        ReadAnswer { feed, states, fixed: Vec::new(), payload_bytes, moved: Vec::new() }
    }

    #[test]
    fn a_module_not_added_has_no_entry_listed_and_every_one_again_once_it_is_back() {
        let mut known = KnownHistory::default();
        let colour = FeedItem::Colour { colour: HexColour::parse("#F28C28").expect("a colour"), picked: NOON };
        let measure = FeedItem::Entry(entry_of_measure(id(1), NOON, RulerMode::Box, (1, 1), "1"));
        let feed: Arc<[FeedItem]> = vec![colour.clone(), measure.clone()].into();
        known.take(ReadAnswer { feed: Some(feed.clone()), ..answer(None, Vec::new(), 0) });
        let revision = known.revision();
        for (missing, left) in [(Module::Hexpick, vec![measure.clone()]), (Module::Hexspan, vec![colour.clone()])] {
            known.leave_out(ModuleSet::NONE.with(missing));
            assert_eq!(known.feed().map(|feed| feed.to_vec()), Some(left), "{missing:?}");
        }
        assert!(known.revision() > revision, "the views draw again");
        assert!(known.entry(&id(1)).is_some(), "left out, not forgotten");
        known.leave_out(ModuleSet::NONE);
        assert_eq!(known.feed().map(|feed| feed.to_vec()), Some(feed.to_vec()));
    }

    #[test]
    fn states_are_kept_until_checked_again_and_dropped_with_their_entry() {
        let mut known = KnownHistory::default();
        assert!(known.feed().is_none());
        let gone = known.take(answer(Some(vec![id(1), id(2)]), vec![(id(1), FileState::Present), (id(2), FileState::Missing)], 40));
        assert_eq!(gone, [(id(2), FileState::Missing)], "found missing: its thumbnails go");
        assert_eq!(known.feed().map(|feed| feed.len()), Some(2));
        let gone = known.take(answer(None, vec![(id(1), FileState::Moved(PathBuf::from(r"D:\b.png"))), (id(2), FileState::Missing)], 40));
        assert!(gone.is_empty(), "missing again: said once");
        assert_eq!(known.state_of(&id(1)), Some(&FileState::Moved(PathBuf::from(r"D:\b.png"))), "checked again");
        assert_eq!(known.state_of(&id(2)), Some(&FileState::Missing), "kept while not checked");
        assert_eq!(known.feed().map(|feed| feed.len()), Some(2), "no list, the last one stays");
        known.take(answer(Some(vec![id(1)]), Vec::new(), 0));
        assert_eq!(known.state_of(&id(2)), None, "gone with its entry");
        assert_eq!(known.payload_bytes(), 0);
    }

    #[test]
    fn the_revision_moves_only_when_the_list_or_a_file_state_does() {
        let mut known = KnownHistory::default();
        known.take(answer(Some(vec![id(1)]), vec![(id(1), FileState::Present)], 0));
        let first = known.revision();
        assert!(first > 0);
        known.take(answer(Some(vec![id(1)]), vec![(id(1), FileState::Present)], 0));
        assert_eq!(known.revision(), first, "the same list and state again changes nothing the rows show");
        known.take(answer(None, vec![(id(1), FileState::Missing)], 0));
        assert_eq!(known.revision(), first + 1, "a file found missing does");
        known.take(answer(Some(vec![id(1), id(2)]), Vec::new(), 0));
        assert_eq!(known.revision(), first + 2, "so does a new entry");
    }

    fn answer_of(feed: Arc<[FeedItem]>) -> ReadAnswer {
        ReadAnswer { feed: Some(feed), states: Vec::new(), fixed: Vec::new(), payload_bytes: 0, moved: Vec::new() }
    }

    #[test]
    fn a_file_on_a_fixed_disk_is_known_so_until_it_is_checked_again() {
        let mut known = KnownHistory::default();
        let checked = vec![(id(1), FileState::Present), (id(2), FileState::Present)];
        known.take(ReadAnswer { fixed: vec![id(1)], ..answer(Some(vec![id(1), id(2)]), checked, 0) });
        assert!(known.on_fixed_drive(&id(1)) && !known.on_fixed_drive(&id(2)), "a stick, a card: not fixed");
        known.take(answer(None, Vec::new(), 0));
        assert!(known.on_fixed_drive(&id(1)), "kept while not checked");
        known.take(answer(None, vec![(id(1), FileState::Present)], 0));
        assert!(!known.on_fixed_drive(&id(1)), "checked again elsewhere");
    }

    #[test]
    fn a_file_sent_to_the_bin_leaves_the_list_at_once_beside_a_held_removal() {
        let mut known = KnownHistory::default();
        known.take(answer(Some(vec![id(3), id(2), id(1)]), Vec::new(), 0));
        let held = [item(&known, 3)];
        known.hold(&held);
        known.drop_now(&[item(&known, 1)]);
        assert_eq!(listed(&known), [id(2)]);
        known.put_back(&held);
        assert_eq!(listed(&known), [id(3), id(2)], "Undo puts back the held one, not the recycled one");
    }

    #[test]
    fn the_clipboard_space_is_unknown_until_an_answer_and_then_counts_the_images_the_list_keeps() {
        use crate::app::module_history::entries::{CaptureNote, CaptureWrite};
        use crate::config::CaptureMode;
        let mut known = KnownHistory::default();
        assert_eq!(known.clipboard_space(), None, "nothing read yet");
        let mut note = CaptureNote::new(id(1), NOON, CaptureMode::Region, (8, 8));
        let png: Arc<[u8]> = Arc::from(&b"\x89PNG kept"[..]);
        let CaptureWrite::Add(shot, _) = note.write(None, Some(&png)) else { panic!("an add") };
        let measure = entry_of_measure(id(2), NOON, RulerMode::Box, (1, 1), "1");
        let items: Arc<[FeedItem]> = Arc::from(vec![FeedItem::Entry(shot), FeedItem::Entry(measure)]);
        known.take(ReadAnswer { payload_bytes: 9, ..answer_of(items) });
        assert_eq!(known.clipboard_space(), Some((9, 1)), "one image of nine bytes; the measure keeps none");
        known.take(answer(Some(Vec::new()), Vec::new(), 0));
        assert_eq!(known.clipboard_space(), Some((0, 0)), "an empty history reads as nothing used");
    }

    fn colours_listed(known: &KnownHistory) -> Vec<(String, i64)> {
        known.feed().map(|feed| feed.iter().filter_map(|item| match item {
            FeedItem::Colour { colour, picked } => Some((colour.canonical_text(), *picked)),
            FeedItem::Entry(_) => None,
        }).collect()).unwrap_or_default()
    }

    #[test]
    fn a_pick_made_here_is_listed_at_once_and_kept_over_a_read_that_lacks_it_until_one_holds_it() {
        let colour = |text: &str| crate::config::HexColour::parse(text).expect("a fixture colour");
        let read = |colours: &[(&str, i64)]| -> Arc<[FeedItem]> {
            colours.iter().map(|(text, picked)| FeedItem::Colour { colour: colour(text), picked: *picked }).collect()
        };
        let mut known = KnownHistory::default();
        known.note_pick(colour("#AAAAAA"), NOON);
        assert!(known.feed().is_none(), "before the first read there is no list to put it in");
        known.take(answer_of(read(&[("#111111", NOON - 10)])));
        assert_eq!(colours_listed(&known), [("#AAAAAA".to_owned(), NOON), ("#111111".to_owned(), NOON - 10)], "a read that lacks the pick still lists it");
        let before = known.revision();
        known.note_pick(colour("#111111"), NOON + 5);
        assert_eq!(colours_listed(&known)[0], ("#111111".to_owned(), NOON + 5), "a repeat moves up");
        assert!(known.revision() > before);
        known.take(answer_of(read(&[("#111111", NOON + 5), ("#AAAAAA", NOON), ("#222222", NOON - 20)])));
        assert_eq!(colours_listed(&known).len(), 3, "the list that holds the picks takes their place");
        known.take(answer_of(read(&[("#222222", NOON - 20)])));
        assert_eq!(colours_listed(&known), [("#222222".to_owned(), NOON - 20)], "and they are not laid over a later read: a clear elsewhere stands");
    }

    fn listed(known: &KnownHistory) -> Vec<EntryId> {
        known.feed().map(|feed| feed.iter().filter_map(|item| match item {
            FeedItem::Entry(entry) => Some(entry.id.clone()),
            FeedItem::Colour { .. } => None,
        }).collect()).unwrap_or_default()
    }

    fn item(known: &KnownHistory, counter: u16) -> FeedItem {
        FeedItem::Entry(known.entry(&id(counter)).expect("listed").clone())
    }

    #[test]
    fn a_held_entry_stays_hidden_across_a_re_read_and_undo_puts_it_back_in_its_place() {
        let mut known = KnownHistory::default();
        known.take(answer(Some(vec![id(3), id(2), id(1)]), Vec::new(), 0));
        let before = known.revision();
        let held = [item(&known, 2)];
        known.hold(&held);
        assert_eq!(listed(&known), [id(3), id(1)]);
        assert!(known.revision() > before, "the views show the list again");
        known.take(answer(Some(vec![id(4), id(3), id(2), id(1)]), Vec::new(), 0));
        assert_eq!(listed(&known), [id(4), id(3), id(1)], "the stores still hold it: it stays hidden, a new one shows");
        known.put_back(&held);
        assert_eq!(listed(&known), [id(4), id(3), id(2), id(1)], "back in its own place");
        assert_eq!(known.entry(&id(2)), Some(match &held[0] { FeedItem::Entry(entry) => entry, _ => unreachable!() }));
    }

    #[test]
    fn a_held_entry_newer_than_the_rest_never_counts_as_the_newest_the_dot_goes_by() {
        let made = |counter: u16, at: i64| FeedItem::Entry(entry_of_measure(EntryId::from_parts(at, 5, counter).expect("in range"), at, RulerMode::Box, (1, 1), "1"));
        let both = || Arc::from(vec![made(2, NOON + 60), made(1, NOON)]);
        let mut known = KnownHistory::default();
        known.take(answer_of(both()));
        known.hold(&[made(2, NOON + 60)]);
        known.take(answer_of(both()));
        let newest = known.feed().and_then(|feed| feed.iter().filter(|item| matches!(item, FeedItem::Entry(_))).map(FeedItem::created).max());
        assert_eq!(newest, Some(NOON), "the dot reads the list as it shows");
    }

    #[test]
    fn a_removal_handed_to_be_written_stays_hidden_until_a_list_without_it_and_shows_again_when_kept() {
        let mut known = KnownHistory::default();
        known.take(answer(Some(vec![id(2), id(1)]), Vec::new(), 0));
        let removed = [item(&known, 2)];
        known.hold(&removed);
        known.let_go(&removed);
        known.take(answer(Some(vec![id(2), id(1)]), Vec::new(), 0));
        assert_eq!(listed(&known), [id(1)], "a read that raced the write does not bring it back");
        known.take(answer(Some(vec![id(1)]), Vec::new(), 0));
        known.take(answer(Some(vec![id(2), id(1)]), Vec::new(), 0));
        assert_eq!(listed(&known), [id(2), id(1)], "once read gone, the same id is no longer hidden");
        let refused = [item(&known, 1)];
        known.hold(&refused);
        known.let_go(&refused);
        known.kept(&[id(1)]);
        assert_eq!(listed(&known), [id(2), id(1)], "the store kept it: it shows again");
    }

    #[test]
    fn a_raised_thumbnail_burns_at_its_first_present_check_and_a_kept_image_at_its_first_listing_and_not_again() {
        use crate::config::CaptureMode;
        use crate::config::module_history::{EntryBody, FileReference, HistoryEntry, Payload, Screenshot};
        let shot = |counter: u16, file: Option<FileReference>, thumb_rev: u32| {
            let payload = file.is_none().then_some(Payload::Kept { bytes: 9 });
            let body = EntryBody::Screenshot(Screenshot { mode: CaptureMode::Region, width: 4, height: 3, file, payload, edited: Some(NOON), thumb_rev });
            FeedItem::Entry(HistoryEntry { id: id(counter), created: NOON, body })
        };
        let file = FileReference { path: PathBuf::from(r"C:\Shots\a.png"), size: 9, written: 9, file_id: None, volume: None };
        let feed = || -> Arc<[FeedItem]> { Arc::from(vec![shot(1, Some(file.clone()), 2), shot(2, None, 3), shot(3, None, 0)]) };
        let mut known = KnownHistory::default();
        let first = known.take(ReadAnswer { states: vec![(id(1), FileState::Present)], ..answer_of(feed()) });
        assert_eq!(first, [(id(2), FileState::Present), (id(1), FileState::Present)], "raised: the older masters go");
        assert_eq!((known.thumb_rev(&id(1)), known.thumb_rev(&id(2))), (2, 3));
        let again = known.take(ReadAnswer { states: vec![(id(1), FileState::Present)], ..answer_of(feed()) });
        assert!(again.is_empty(), "once a run");
    }

    #[test]
    fn a_drive_not_connected_or_a_file_never_checked_burns_nothing_and_a_change_burns_once() {
        let mut known = KnownHistory::default();
        let quiet = vec![(id(1), FileState::DriveAbsent), (id(2), FileState::NotChecked), (id(3), FileState::Present)];
        assert!(known.take(answer(Some(vec![id(1), id(2), id(3)]), quiet, 0)).is_empty());
        let back = vec![(id(1), FileState::Missing)];
        assert_eq!(known.take(answer(None, back, 0)), [(id(1), FileState::Missing)], "missing once checked again");
        let edited = FileState::Changed { now_at: None };
        assert_eq!(known.take(answer(None, vec![(id(3), edited.clone())], 0)), [(id(3), edited.clone())], "changed: the old pixels go");
        let moved_on = FileState::Changed { now_at: Some(PathBuf::from(r"D:\b.png")) };
        assert!(known.take(answer(None, vec![(id(3), moved_on)], 0)).is_empty(), "still changed: burnt once");
        assert_eq!(known.take(answer(None, vec![(id(3), FileState::Missing)], 0)), [(id(3), FileState::Missing)]);
    }
}
