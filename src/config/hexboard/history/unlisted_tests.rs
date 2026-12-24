//! Items' files the index does not name: listed as ordinary items once no
//! process can be about to list them, and never twice for one content.

use super::StoreCondition;
use super::rebuild_tests::{after, held, pin};
use super::test_store::{NOW, blob_path, damage, files_under, folder, formats, ingest, item, listed, set_aside, store};
use crate::config::scratch::ScratchDirectory;

#[test]
fn a_file_the_index_does_not_name_is_an_ordinary_item_once_it_is_not_new() {
    let scratch = ScratchDirectory::new("hexboard_index_older");
    let mut first = store(&scratch);
    ingest(&mut first, 1);
    let gone = ingest(&mut first, 3);
    let index = folder(&scratch).join("index.hbx");
    let old = std::fs::read(&index).unwrap();
    let newer = ingest(&mut first, 2);
    pin(&mut first, newer);
    first.save(NOW, |contents| contents.delete(gone)).unwrap();
    std::fs::write(&index, old).unwrap();

    let mut later = store(&scratch);
    let before = files_under(&folder(&scratch));
    // A file this new may be about to be listed by the process that wrote it.
    let used = |contents: &super::Contents| contents.entries.iter().map(|entry| entry.item.used).collect::<Vec<_>>();
    let early = later.load(after(5));
    assert_eq!((used(&early), early.condition), (vec![1], StoreCondition::Read));
    let contents = later.load(after(15));
    assert_eq!((used(&contents), contents.condition), (vec![2, 1], StoreCondition::Read));
    assert_eq!(files_under(&folder(&scratch)), before, "loading writes nothing");

    let year = 365 * 24 * 60;
    let saved = later.save(after(year), |_| {}).unwrap();
    assert_eq!((used(&saved), saved.condition), (vec![2, 1], StoreCondition::Read));
    assert_eq!(later.read_body(newer).unwrap(), formats(2));
}

#[test]
fn a_file_left_unlisted_is_listed_at_once_for_the_one_that_adds_and_goes_when_another_holds_its_content() {
    let scratch = ScratchDirectory::new("hexboard_left_unlisted");
    let mut first = store(&scratch);
    ingest(&mut first, 1);
    let left = first.add_blob(item(2), None, &formats(2), NOW).unwrap();
    let twin = first.add_blob(item(1), None, &formats(1), NOW).unwrap();
    drop(first);
    let mut later = store(&scratch);
    assert_eq!(listed(&mut later), [1], "they may be about to be listed");
    assert_eq!(later.load(after(15)).entries.len(), 2);
    later.set_alone(true);
    let contents = later.save(NOW, |_| {}).unwrap();
    assert_eq!((contents.entries.len(), contents.condition), (2, StoreCondition::Read));
    assert_eq!(contents.entries[0].item.id, left.id);
    assert!(!blob_path(&folder(&scratch), twin.id).exists(), "one item holds what it held");
}

#[test]
fn an_item_listed_again_by_a_retry_keeps_the_pin_it_got_meanwhile() {
    let scratch = ScratchDirectory::new("hexboard_added_twice");
    let mut store = store(&scratch);
    let added = store.add_blob(item(1), None, &formats(1), NOW).unwrap();
    store.save(NOW, |contents| contents.push_front(added.clone())).unwrap();
    pin(&mut store, added.id);
    let saved = store.save(NOW, |contents| contents.push_front(added)).unwrap();
    assert_eq!((saved.entries.len(), saved.entries[0].item.pinned), (1, true));
}

#[test]
fn a_file_left_unlisted_takes_the_place_of_a_listed_one_that_does_not_read() {
    for held_open in [false, true] {
        let scratch = ScratchDirectory::new("hexboard_twin_damaged");
        let mut first = store(&scratch);
        let bad = ingest(&mut first, 1);
        pin(&mut first, bad);
        let good = first.add_blob(item(1), None, &formats(1), NOW).unwrap().id;
        let blob = blob_path(&folder(&scratch), bad);
        let handle = held_open.then(|| held(&blob, 0));
        if !held_open {
            damage(&blob, 1);
        }
        let mut later = store(&scratch);
        later.set_alone(true);
        let saved = later.save(NOW, |_| {}).unwrap();
        let kept = saved.entries.iter().find(|entry| entry.item.id == good).expect("listed");
        assert!(kept.item.pinned && !kept.damaged);
        assert_eq!(later.read_body(good).unwrap(), formats(1));
        let other = saved.entries.iter().find(|entry| entry.item.id == bad).expect("still listed");
        assert_eq!((other.damaged, set_aside(&blob).exists()), (!held_open, !held_open));
        drop(handle);
    }
}

#[test]
fn an_item_added_and_not_listed_yet_is_not_listed_by_another_save() {
    let scratch = ScratchDirectory::new("hexboard_added_waits");
    let mut store = store(&scratch);
    ingest(&mut store, 1);
    let waiting = store.add_blob(item(2), None, &formats(2), NOW).unwrap();
    let given_up = store.add_blob(item(3), None, &formats(3), NOW).unwrap();
    let saved = store.save(after(60), |contents| contents.delete(given_up.id)).unwrap();
    assert_eq!((saved.entries.len(), saved.condition), (1, StoreCondition::Read));
    assert!(!blob_path(&folder(&scratch), given_up.id).exists());
    store.save(after(60), |contents| contents.push_front(waiting)).unwrap();
    assert_eq!(listed(&mut store), [2, 1]);
}
