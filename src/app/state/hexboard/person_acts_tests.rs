//! What the person's acts do to a scratch store: what they delete is off the
//! disk at once, pins are kept within their limits, and a clear leaves what it
//! says it leaves.

use super::history_keeper::HistoryKeeper;
use super::person_acts::{ActOutcome, LeftCopy, PersonAct};
use super::test_captures::{LIMITS, NOW, at, blobs, folder, heads, ingest, items, keeper, recording, sourced, take, text, too_large};
use crate::config::{ClearLeft, StoreCondition};
use crate::config::hexboard_test_store::files_under;
use crate::config::scratch::ScratchDirectory;
use crate::hexboard::{AskedLimits, Limits};
use crate::platform::ClipboardFormat;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

fn id_of(keeper: &HistoryKeeper, head: &str) -> u64 {
    items(keeper).iter().find(|item| item.head == head).expect("listed").id
}

fn pin(keeper: &mut HistoryKeeper, head: &str) -> Option<ActOutcome> {
    let id = id_of(keeper, head);
    keeper.act(PersonAct::Pin { id, on: true }, NOW)
}

#[test]
fn a_delete_takes_the_file_at_once_unless_the_item_was_copied_again() {
    let scratch = ScratchDirectory::new("acts_delete");
    let folder = folder(&scratch);
    let mut keeper = recording(&folder);
    ingest(&mut keeper, vec![text("one"), text("two")], LIMITS, at(NOW));
    let id = id_of(&keeper, "one");
    take(&mut keeper, text("one"), NOW + 1);
    assert!(keeper.act(PersonAct::Delete { id, copies: 1 }, NOW).is_none());
    assert_eq!((heads(&keeper).len(), blobs(&scratch)), (2, 2), "copied again meanwhile");
    keeper.act(PersonAct::Delete { id, copies: 2 }, NOW);
    assert_eq!((heads(&keeper), blobs(&scratch), keeper.save_in()), (vec!["two".to_owned()], 1, None));
    take(&mut keeper, text("one"), NOW + 2);
    assert_eq!(items(&keeper)[0].copies, 1, "the same words are a new copy");
    keeper.rest(at(NOW));
    let id = id_of(&keeper, "two");
    keeper.act(PersonAct::Delete { id, copies: 1 }, NOW);
    assert_eq!(blobs(&scratch), 1, "while nothing is recorded too");
    drop(keeper);
    assert_eq!(heads(&self::keeper(&folder)), ["one"]);
}

#[test]
fn what_an_app_gave_goes_pinned_or_not_whatever_the_case_of_its_name() {
    let scratch = ScratchDirectory::new("acts_from");
    let mut keeper = recording(&folder(&scratch));
    let from = |words: &str, app: &str| sourced(text(words), app);
    ingest(&mut keeper, vec![from("one", "Vault.exe"), from("two", "VAULT.EXE"), from("three", "notes.exe"), text("four")], LIMITS, at(NOW));
    pin(&mut keeper, "one");
    keeper.act(PersonAct::DeleteFrom("vault.exe".to_owned()), NOW);
    assert_eq!((heads(&keeper), blobs(&scratch)), (vec!["four".to_owned(), "three".to_owned()], 2));
}

#[test]
fn a_pin_is_kept_across_runs_and_refused_past_its_limit() {
    let scratch = ScratchDirectory::new("acts_pin");
    let folder = folder(&scratch);
    let mut keeper = recording(&folder);
    ingest(&mut keeper, (0..101).map(|number| text(&format!("copy {number}"))).collect(), LIMITS, at(NOW));
    for number in 0..100 {
        assert!(pin(&mut keeper, &format!("copy {number}")).is_none(), "{number}");
    }
    assert!(pin(&mut keeper, "copy 100") == Some(ActOutcome::PinRefused));
    let id = id_of(&keeper, "copy 0");
    keeper.act(PersonAct::Pin { id, on: false }, NOW);
    assert!(pin(&mut keeper, "copy 100").is_none(), "one was unpinned");
    keeper.rest(at(NOW));
    drop(keeper);
    let pinned = items(&self::keeper(&folder)).iter().filter(|item| item.pinned).count();
    assert_eq!(pinned, 100);
}

#[test]
fn a_clear_keeps_the_pins_until_they_are_asked_for_too() {
    let scratch = ScratchDirectory::new("acts_clear");
    let mut keeper = recording(&folder(&scratch));
    ingest(&mut keeper, vec![text("one"), text("two"), text("three")], LIMITS, at(NOW));
    pin(&mut keeper, "two");
    assert!(keeper.act(PersonAct::Clear { pinned: false }, NOW) == Some(ActOutcome::Cleared { left: false }));
    assert_eq!((heads(&keeper), blobs(&scratch)), (vec!["two".to_owned()], 1), "a pin made a moment before holds");
    take(&mut keeper, text("four"), NOW);
    assert!(keeper.act(PersonAct::Clear { pinned: true }, NOW) == Some(ActOutcome::Cleared { left: false }));
    assert_eq!((heads(&keeper).len(), blobs(&scratch), keeper.save_in()), (0, 0, None));
    take(&mut keeper, text("four"), NOW);
    assert_eq!(heads(&keeper), ["four"], "recording goes on");
}

#[test]
fn clearing_everything_starts_a_new_key_and_recording_goes_on() {
    let scratch = ScratchDirectory::new("acts_everything");
    let folder = folder(&scratch);
    let mut keeper = recording(&folder);
    take(&mut keeper, text("one"), NOW);
    pin(&mut keeper, "one");
    keeper.save(NOW);
    let before = files_under(&folder);
    assert!(keeper.act(PersonAct::ClearEverything, NOW) == Some(ActOutcome::Cleared { left: false }));
    assert_eq!((heads(&keeper).len(), blobs(&scratch)), (0, 0));
    take(&mut keeper, text("two"), NOW);
    keeper.save(NOW);
    let after = files_under(&folder);
    assert!(after.iter().all(|file| !before.contains(file)), "nothing of the old store is left, its key least of all");
    drop(keeper);
    let again = self::keeper(&folder);
    assert_eq!((heads(&again), again.model().condition), (vec!["two".to_owned()], StoreCondition::Read));
}

/// The file `name` of the store held as another program may hold it.
fn in_use(folder: &Path, name: &str) -> std::fs::File {
    const SHARE_READ: u32 = 1;
    std::fs::OpenOptions::new().read(true).share_mode(SHARE_READ).open(folder.join(name)).expect("opens")
}

#[test]
fn a_clear_that_leaves_the_old_list_says_so_and_writes_over_it_later() {
    for act in [PersonAct::ClearEverything, PersonAct::Clear { pinned: true }] {
        let scratch = ScratchDirectory::new("acts_in_part");
        let folder = folder(&scratch);
        let mut keeper = recording(&folder);
        take(&mut keeper, text("one"), NOW);
        keeper.save(NOW);
        let list = std::fs::read(folder.join("index.hbx")).expect("written");
        let held = in_use(&folder, "index.hbx");
        let left = if act == PersonAct::ClearEverything { ClearLeft::ListAndKey } else { ClearLeft::List };
        assert!(keeper.act(act, NOW) == Some(ActOutcome::ClearedInPart(left)));
        assert_eq!((heads(&keeper).len(), blobs(&scratch)), (0, 0));
        let standing = keeper.model().standing;
        assert!(standing.list_left && !standing.in_use && keeper.save_in().is_some());
        drop(held);
        keeper.save(NOW);
        assert_ne!(std::fs::read(folder.join("index.hbx")).expect("written"), list);
        assert!(!keeper.model().standing.list_left && keeper.save_in().is_none());
    }
}

#[test]
fn a_clear_that_left_items_says_neither_that_they_went_nor_that_a_removed_one_is_in_use() {
    let scratch = ScratchDirectory::new("acts_items_left");
    let folder = folder(&scratch);
    let mut keeper = recording(&folder);
    take(&mut keeper, text("one"), NOW);
    keeper.save(NOW);
    let blob = files_under(&folder).into_iter().map(|(name, _)| name).find(|name| name.ends_with(".hbi")).expect("kept");
    let held = [in_use(&folder, "index.hbx"), in_use(&folder, &blob)];
    assert!(keeper.act(PersonAct::ClearEverything, NOW) == Some(ActOutcome::ClearedInPart(ClearLeft::Items)));
    let standing = keeper.model().standing;
    assert_eq!((heads(&keeper).len(), standing.list_left, standing.in_use), (1, false, false), "it is still listed");
    drop(held);
}

#[test]
fn a_deleted_item_whose_file_is_in_use_is_said_until_it_is_erased_in_the_next_run_too() {
    let scratch = ScratchDirectory::new("acts_in_use");
    let folder = folder(&scratch);
    let mut keeper = recording(&folder);
    take(&mut keeper, text("one"), NOW);
    keeper.save(NOW);
    let blob = files_under(&folder).into_iter().map(|(name, _)| name).find(|name| name.ends_with(".hbi")).expect("kept");
    let held = in_use(&folder, &blob);
    let id = id_of(&keeper, "one");
    keeper.act(PersonAct::Delete { id, copies: 1 }, NOW);
    assert_eq!((heads(&keeper).len(), blobs(&scratch), keeper.model().standing.in_use), (0, 1, true));
    drop(keeper);
    let mut keeper = self::keeper(&folder);
    assert!(keeper.model().standing.in_use, "said as the panel next opens");
    drop(held);
    keeper.save(NOW);
    assert_eq!((blobs(&scratch), keeper.model().standing.in_use), (0, false));
}

#[test]
fn the_items_past_lowered_limits_wait_for_the_answer() {
    let scratch = ScratchDirectory::new("acts_held");
    let mut keeper = recording(&folder(&scratch));
    let at_most = |max_items| Limits { max_items, ..LIMITS };
    ingest(&mut keeper, (0..30).map(|number| text(&format!("copy {number}"))).collect(), LIMITS, at(NOW));
    ingest(&mut keeper, vec![text("copy 30")], at_most(4), at(NOW));
    let held = |keeper: &HistoryKeeper| (keeper.model().standing.held, items(keeper).len());
    assert_eq!(held(&keeper), (27, 31));
    assert_eq!(keeper.model().standing.in_force, Some(LIMITS));
    assert_eq!(keeper.model().standing.about, AskedLimits { items: true, ..AskedLimits::default() });
    let id = id_of(&keeper, "copy 0");
    keeper.act(PersonAct::Delete { id, copies: 1 }, NOW);
    assert_eq!(held(&keeper), (26, 30), "one less to ask about");
    keeper.act(PersonAct::Refuse, NOW);
    assert_eq!(held(&keeper), (0, 30));
    ingest(&mut keeper, vec![text("copy 31")], at_most(4), at(NOW));
    keeper.act(PersonAct::Agree(at_most(4)), NOW);
    assert_eq!((held(&keeper), blobs(&scratch)), ((0, 4), 4));
}

#[test]
fn an_answer_applies_the_limits_as_they_are_by_then() {
    let scratch = ScratchDirectory::new("acts_limits_since");
    let mut keeper = recording(&folder(&scratch));
    let at_most = |max_items| Limits { max_items, ..LIMITS };
    let held = |keeper: &HistoryKeeper| (keeper.model().standing.held, items(keeper).len());
    let copies = |from: usize, to: usize| (from..to).map(|number| text(&format!("copy {number}"))).collect::<Vec<_>>();
    ingest(&mut keeper, copies(0, 30), LIMITS, at(NOW));
    ingest(&mut keeper, copies(30, 31), at_most(20), at(NOW));
    assert_eq!(held(&keeper), (11, 31));
    // Raised again, and answered before the store heard of it.
    keeper.act(PersonAct::Agree(LIMITS), NOW);
    assert_eq!((held(&keeper), blobs(&scratch)), ((0, 31), 31), "nothing goes");
    // Heard of it, nothing is asked; an answer on its way then finds nothing.
    ingest(&mut keeper, copies(31, 32), at_most(20), at(NOW));
    keeper.follow_limits(LIMITS, at(NOW));
    assert_eq!(held(&keeper), (0, 32));
    keeper.act(PersonAct::Agree(LIMITS), NOW);
    assert_eq!((held(&keeper), blobs(&scratch)), ((0, 32), 32));
}

#[test]
fn a_lowered_limit_is_asked_about_at_once_recording_or_not_and_takes_nothing_by_itself() {
    let scratch = ScratchDirectory::new("acts_limits_follow");
    let folder = folder(&scratch);
    let mut keeper = recording(&folder);
    let at_most = |max_items| Limits { max_items, ..LIMITS };
    let held = |keeper: &HistoryKeeper| (keeper.model().standing.held, items(keeper).len());
    ingest(&mut keeper, (0..30).map(|number| text(&format!("copy {number}"))).collect(), LIMITS, at(NOW));
    // Off or paused, the store has no right to record.
    keeper.rest(at(NOW));
    for (limit, asks) in [(29, 1), (10, 20), (20, 10), (30, 0), (12, 18)] {
        keeper.follow_limits(at_most(limit), at(NOW));
        assert_eq!(held(&keeper), (asks, 30), "{limit}");
    }
    drop(keeper);
    // The next run asks as well: the limits in force are the store's.
    let mut keeper = recording(&folder);
    ingest(&mut keeper, vec![text("copy 30")], at_most(12), at(NOW));
    assert_eq!(held(&keeper), (19, 31), "a copy takes none either");
    keeper.act(PersonAct::Agree(at_most(12)), NOW);
    assert_eq!((held(&keeper), blobs(&scratch)), ((0, 12), 12));
}

#[test]
fn a_store_whose_key_is_lost_is_said_until_the_person_was_told() {
    let scratch = ScratchDirectory::new("acts_key_lost");
    let folder = folder(&scratch);
    let mut first = recording(&folder);
    take(&mut first, text("one"), NOW);
    first.rest(at(NOW));
    drop(first);
    let key = files_under(&folder).into_iter().map(|(name, _)| name).find(|name| name.contains("key")).expect("a key file");
    std::fs::write(folder.join(&key), b"no key").expect("written");
    let mut keeper = recording(&folder);
    assert_eq!((heads(&keeper).len(), keeper.model().standing.key_lost), (0, true));
    take(&mut keeper, text("two"), NOW);
    keeper.save(NOW);
    assert!(keeper.model().standing.key_lost, "a new history begun says nothing");
    keeper.act(PersonAct::Told, NOW);
    assert!(!keeper.model().standing.key_lost && heads(&keeper) == ["two"]);
}

#[test]
fn a_copy_too_large_is_told_with_its_size_and_its_place_on_the_clipboard() {
    let scratch = ScratchDirectory::new("acts_too_large");
    let mut keeper = recording(&folder(&scratch));
    let mut capture = too_large(text("one"), ClipboardFormat::Png);
    (capture.largest_left, capture.sequence) = (48 << 20, 7);
    take(&mut keeper, capture, NOW);
    assert_eq!(keeper.too_large, Some(LeftCopy { bytes: 48 << 20, sequence: 7 }));
}

#[test]
fn a_rebuilt_list_is_cleared_with_its_pins_kept_only_once_the_person_was_told() {
    let scratch = ScratchDirectory::new("acts_rebuilt");
    let folder = folder(&scratch);
    let mut first = recording(&folder);
    ingest(&mut first, vec![text("one"), text("two")], LIMITS, at(NOW));
    first.rest(at(NOW));
    drop(first);
    std::fs::remove_file(folder.join("index.hbx")).expect("removed");
    let mut keeper = recording(&folder);
    assert_eq!(keeper.model().condition, StoreCondition::Rebuilt);
    let id = id_of(&keeper, "one");
    keeper.act(PersonAct::Delete { id, copies: items(&keeper)[0].copies }, NOW);
    assert_eq!((heads(&keeper), blobs(&scratch)), (vec!["two".to_owned()], 1), "a delete is the person's own");
    assert!(keeper.act(PersonAct::Clear { pinned: false }, NOW) == Some(ActOutcome::NotTold));
    keeper.act(PersonAct::Told, NOW);
    assert_eq!((keeper.model().condition, blobs(&scratch)), (StoreCondition::Read, 1));
    assert!(keeper.act(PersonAct::Clear { pinned: false }, NOW) == Some(ActOutcome::Cleared { left: false }));
    assert_eq!(blobs(&scratch), 0);
}
