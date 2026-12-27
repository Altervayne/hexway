//! Items put back on the clipboard, as the history's list sees them.

use super::copy_writer::NotReady;
use super::person_acts::PersonAct;
use super::test_captures::{LIMITS, NOW, at, folder, heads, ingest, items, recording, store, take, text};
use crate::config::scratch::ScratchDirectory;
use crate::hexboard::Limits;
use crate::platform::Capture;

/// `capture`, naming the item `id`.
fn naming(id: u64, mut capture: Capture) -> Capture {
    capture.written_back = Some(id);
    capture
}

#[test]
fn an_item_put_back_moves_to_the_front_and_one_deleted_or_trimmed_meanwhile_stays_away() {
    let scratch = ScratchDirectory::new("paste_origin");
    let mut keeper = recording(&folder(&scratch));
    take(&mut keeper, text("one"), NOW);
    take(&mut keeper, text("two"), NOW + 1);
    let (two, one) = (items(&keeper)[0].id, items(&keeper)[1].id);
    let back = |id| naming(id, Capture::default());
    take(&mut keeper, back(one), NOW + 2);
    let list = items(&keeper);
    assert_eq!(list.iter().map(|item| (item.id, item.copies)).collect::<Vec<_>>(), [(one, 1), (two, 1)]);

    // Another copy comes while the item is on its way, and the limits trim it.
    assert!(keeper.unseal(two, false).is_ok());
    let one_kept = Limits { max_items: 1, ..LIMITS };
    ingest(&mut keeper, vec![text("three")], one_kept, at(NOW + 3));
    keeper.act(PersonAct::Agree(one_kept), NOW + 3);
    assert!(matches!(keeper.unseal(two, false), Err(NotReady::NotListed)));
    let owed = keeper.owed.len();
    assert!(!keeper.note_use(two, NOW + 4) && keeper.owed.len() == owed);
    take(&mut keeper, back(two), NOW + 5);
    keeper.save(NOW + 6);
    assert_eq!(items(&keeper).iter().map(|item| item.head.as_str()).collect::<Vec<_>>(), ["three"]);
}

#[test]
fn a_name_this_history_does_not_know_is_an_ordinary_copy_and_one_it_gave_never_comes_back() {
    let scratch = ScratchDirectory::new("paste_unknown_name");
    let mut keeper = recording(&folder(&scratch));
    take(&mut keeper, text("one"), NOW);
    let one = items(&keeper)[0].id;
    take(&mut keeper, naming(one ^ 1, text("from elsewhere")), NOW + 1);
    assert_eq!(heads(&keeper), ["from elsewhere", "one"]);
    take(&mut keeper, naming(one, text("one")), NOW + 2);
    assert_eq!(heads(&keeper), ["one", "from elsewhere"]);
    assert_eq!(items(&keeper)[0].copies, 1, "put back, not copied again");

    // Unsealed, then trimmed: its content comes back without its marks.
    assert!(keeper.unseal(one, false).is_ok());
    let one_kept = Limits { max_items: 1, ..LIMITS };
    ingest(&mut keeper, vec![text("two")], one_kept, at(NOW + 3));
    keeper.act(PersonAct::Agree(one_kept), NOW + 3);
    take(&mut keeper, naming(one, text("one")), NOW + 4);
    assert_eq!(heads(&keeper), ["two"]);
}

#[test]
fn a_use_noted_without_the_right_to_record_leaves_the_limits_and_the_clock_of_the_one_that_has_it() {
    let scratch = ScratchDirectory::new("paste_without_right");
    let folder = folder(&scratch);
    let mut paused = recording(&folder);
    take(&mut paused, text("one"), NOW);
    take(&mut paused, text("two"), NOW + 1);
    paused.rest(at(NOW + 2));
    let one = items(&paused)[1].id;
    let mut other = recording(&folder);
    let raised = Limits { max_items: 900, ..LIMITS };
    ingest(&mut other, vec![text("three")], raised, at(NOW + 5000));
    other.save(NOW + 5000);
    let before = store(&folder).load(NOW + 5000);

    assert!(paused.note_use(one, NOW + 6000));
    paused.save(NOW + 6000);
    let after = store(&folder).load(NOW + 6000);
    let heads: Vec<_> = after.entries.iter().map(|entry| entry.item.head.as_str()).collect();
    assert_eq!(heads, ["one", "three", "two"]);
    assert_eq!((after.applied, after.clock), (before.applied, before.clock));
    assert_eq!(after.applied, Some(raised));
    assert!(paused.owed.is_empty());
}
