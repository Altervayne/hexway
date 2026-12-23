//! A removal held for Undo, driven without the app around it: it ends, and
//! hands back what writing it asks, when its time is up, when the window
//! closes or the app quits (both end it the same way), and when the next
//! removal comes; files sent to the Recycle Bin meanwhile leave the list at
//! once and never end it; Remove missing writes only what is still missing;
//! and what is still held as the history drops is written by the writer.

// -- Std Imports --
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::ModuleHistoryApp;
use super::hold::{HistoryHold, HoldKind};
use crate::app::module_history::{FeedItem, ReadAnswer, StoreFolders, UNTIMED, WriterCommand, WriterHands, entry_of_measure, entry_of_text};
use crate::config::{HexColour, RulerMode};
use crate::config::module_history::{EntryId, FileState, read_history, spool_count};
use crate::config::scratch::ScratchDirectory;

const NOON: i64 = 1_794_560_400;

fn measure(counter: u16) -> FeedItem {
    FeedItem::Entry(entry_of_measure(EntryId::from_parts(NOON, 5, counter).expect("in range"), NOON, RulerMode::Box, (1, 1), "1"))
}

/// An entry of Hexsnap's, which has a file to be found missing.
fn text(counter: u16) -> FeedItem {
    FeedItem::Entry(entry_of_text(EntryId::from_parts(NOON, 6, counter).expect("in range"), NOON, "a", false).0)
}

fn id_of(item: &FeedItem) -> EntryId {
    let FeedItem::Entry(entry) = item else { panic!("an entry") };
    entry.id.clone()
}

/// A history whose reader listed `items`, their files in `states`.
fn history_of(items: &[FeedItem], states: Vec<(EntryId, FileState)>) -> ModuleHistoryApp {
    let mut history = ModuleHistoryApp::new(None, WriterHands::SYSTEM);
    let answer = ReadAnswer { feed: Some(Arc::from(items.to_vec())), states, fixed: Vec::new(), payload_bytes: 0, moved: Vec::new() };
    history.known.take(answer);
    history
}

fn listed(history: &ModuleHistoryApp) -> Vec<EntryId> {
    history.known.feed().map(|feed| feed.iter().map(id_of).collect()).unwrap_or_default()
}

fn purged(commit: &super::hold::Commit) -> Vec<EntryId> {
    commit.purges.iter().flat_map(|(_, ids, _)| ids.clone()).collect()
}

fn colour(text: &str, picked: i64) -> FeedItem {
    FeedItem::Colour { colour: HexColour::parse(text).expect("a fixture colour"), picked }
}

fn colours_listed(history: &ModuleHistoryApp) -> Vec<String> {
    let feed = history.known.feed().map(|feed| feed.to_vec()).unwrap_or_default();
    feed.iter().filter_map(|item| match item {
        FeedItem::Colour { colour, .. } => Some(colour.canonical_text()),
        FeedItem::Entry(_) => None,
    }).collect()
}

#[test]
fn a_colour_removed_goes_with_its_pick_and_undo_puts_it_back_where_it_was() {
    let items = [colour("#111111", NOON + 3), colour("#222222", NOON + 2), colour("#333333", NOON + 1), colour("#444444", UNTIMED)];
    let mut history = history_of(&items, Vec::new());
    let whole = colours_listed(&history);
    history.hold_removal(vec![items[1].clone()], HoldKind::Remove, Instant::now());
    assert_eq!(colours_listed(&history), ["#111111", "#333333", "#444444"], "it leaves the Colours view at once");
    assert!(history.undo_hold());
    assert_eq!(colours_listed(&history), whole, "Undo restores it in its place, the untimed one still last");
    history.hold_removal(vec![items[1].clone(), items[3].clone()], HoldKind::Clear, Instant::now());
    let commit = history.end_hold().expect("written");
    assert_eq!(
        commit.colours,
        [(HexColour { red: 0x22, green: 0x22, blue: 0x22 }, NOON + 2), (HexColour { red: 0x44, green: 0x44, blue: 0x44 }, UNTIMED)],
        "each with the pick it removes, an untimed one with none, so a later pick of it stays"
    );
    assert!(commit.purges.is_empty(), "the stars are Hexpick's other file, and no entry of a store is touched");
}

#[test]
fn a_clear_of_some_of_the_entries_purges_those_only_and_undo_puts_back_exactly_them() {
    let items = [measure(1), measure(2), text(3), measure(4)];
    let mut history = history_of(&items, Vec::new());
    let shown = vec![items[1].clone(), items[3].clone()];
    history.hold_removal(shown, HoldKind::Clear, Instant::now());
    assert_eq!(listed(&history), [id_of(&items[0]), id_of(&items[2])], "the others stay listed");
    assert!(history.undo_hold());
    assert_eq!(listed(&history), items.iter().map(id_of).collect::<Vec<_>>(), "Undo restores those two in their places");
    history.hold_removal(vec![items[1].clone(), items[3].clone()], HoldKind::Clear, Instant::now());
    let commit = history.end_hold().expect("written");
    assert_eq!(purged(&commit), [id_of(&items[1]), id_of(&items[3])]);
    assert!(commit.purges.iter().all(|(_, _, scope)| *scope == crate::config::module_history::PurgeScope::Entries), "a store with entries left is never emptied");
}

#[test]
fn the_hold_is_written_once_its_time_is_up_and_not_before() {
    let items = [measure(1), measure(2)];
    let mut history = history_of(&items, Vec::new());
    let start = Instant::now();
    assert!(history.hold_removal(vec![items[0].clone()], HoldKind::Remove, start).is_none(), "nothing held before");
    assert_eq!(listed(&history), [id_of(&items[1])]);
    assert!(history.step_hold(start + Duration::from_secs(9), false).is_none());
    assert!(history.step_hold(start + Duration::from_secs(60), true).is_none(), "the pointer on the toast holds the count");
    let commit = history.step_hold(start + Duration::from_secs(61), false).expect("its time is up");
    assert_eq!(purged(&commit), [id_of(&items[0])]);
    assert!(history.hold.is_none() && !history.undo_hold(), "written: no Undo left");
    assert_eq!(listed(&history), [id_of(&items[1])], "and it stays hidden until a list without it is read");
}

#[test]
fn a_close_or_a_quit_writes_the_hold_at_once_and_the_next_removal_writes_the_first() {
    let items = [measure(1), measure(2), measure(3)];
    let mut history = history_of(&items, Vec::new());
    let now = Instant::now();
    history.hold_removal(vec![items[0].clone()], HoldKind::Remove, now);
    let first = history.hold_removal(vec![items[1].clone()], HoldKind::Remove, now).expect("the first is written");
    assert_eq!(purged(&first), [id_of(&items[0])]);
    assert!(history.hold.as_ref().is_some_and(|hold| hold.items == [items[1].clone()]), "the second is held");
    let closed = history.end_hold().expect("the close writes it");
    assert_eq!(purged(&closed), [id_of(&items[1])]);
    assert!(history.end_hold().is_none(), "once");
    assert_eq!(listed(&history), [id_of(&items[2])]);
}

#[test]
fn files_sent_to_the_bin_leave_at_once_and_the_removal_held_keeps_its_undo() {
    let items = [measure(1), measure(2), measure(3)];
    let mut history = history_of(&items, Vec::new());
    history.hold_removal(vec![items[0].clone()], HoldKind::Remove, Instant::now());
    let recycled = history.purge_now(&[items[1].clone()]);
    assert_eq!(purged(&recycled), [id_of(&items[1])]);
    assert!(history.hold.is_some(), "the held removal is still held");
    assert!(history.undo_hold());
    assert_eq!(listed(&history), [id_of(&items[0]), id_of(&items[2])], "Undo puts back the held one only");
}

#[test]
fn remove_missing_writes_only_what_is_still_missing_and_shows_the_rest_again() {
    let items = [text(1), text(2)];
    let missing = vec![(id_of(&items[0]), FileState::Missing), (id_of(&items[1]), FileState::Missing)];
    let mut history = history_of(&items, missing);
    history.hold_removal(items.to_vec(), HoldKind::Missing, Instant::now());
    assert!(listed(&history).is_empty());
    // The drive came back meanwhile: the second file is there again.
    let answer = ReadAnswer { feed: None, states: vec![(id_of(&items[1]), FileState::Present)], fixed: Vec::new(), payload_bytes: 0, moved: Vec::new() };
    history.known.take(answer);
    let commit = history.end_hold().expect("written");
    assert_eq!(purged(&commit), [id_of(&items[0])]);
    assert_eq!(listed(&history), [id_of(&items[1])], "found again: it shows, not purged");
}

#[test]
fn the_entries_still_held_as_the_history_drops_are_written_by_the_writer() {
    let scratch = ScratchDirectory::new("module_history_hold_drop");
    let folders = StoreFolders { hexsnap: scratch.path.join("snap"), hexspan: scratch.path.join("span") };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("after 1970").as_secs() as i64;
    let made = |counter| entry_of_measure(EntryId::from_parts(now, 7, counter).expect("in range"), now, RulerMode::Box, (3, 4), "3 x 4");
    let (kept, held) = (made(1), made(2));
    let mut history = ModuleHistoryApp::new(Some(folders.clone()), WriterHands::SYSTEM);
    history.send(WriterCommand::Add(kept.clone(), None));
    history.send(WriterCommand::Add(held.clone(), None));
    history.hold = Some(HistoryHold::new(vec![FeedItem::Entry(held)], HoldKind::Remove, Instant::now()));
    drop(history);
    // A drop leaves a writer slower than the stop deadline to finish on its
    // own, so what it writes is waited for; only a hang reaches the limit.
    let written = || {
        spool_count(&folders.hexspan) == 0
            && read_history(&folders.hexspan, now).is_ok_and(|read| read.entries.iter().map(|entry| &entry.id).eq([&kept.id]))
    };
    let began = Instant::now();
    while !written() && began.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let read = read_history(&folders.hexspan, now).expect("the store reads");
    let ids: Vec<&EntryId> = read.entries.iter().map(|entry| &entry.id).collect();
    assert_eq!(ids, [&kept.id], "the held one was purged within the writer's stop");
}
