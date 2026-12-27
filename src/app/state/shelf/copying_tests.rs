//! What a file's copy does to the shelf that shows, its undo and what leaves,
//! and, read in the source, when each is asked for.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::content::Notice;
use super::copying::Copying;
use super::stand_tests::{body, in_order};
use crate::app::shelf_copies::Copied;
use crate::config::{ShelfChange, ShelfRecord};

const COPYING: &str = include_str!("copying.rs");
const SAVING: &str = include_str!("saving.rs");

fn on(paths: &[&str]) -> ShelfRecord {
    let mut record = ShelfRecord::default();
    ShelfChange::Put { paths: paths.iter().map(PathBuf::from).collect(), now: 7 }.apply(&mut record);
    record
}

const FROM: &str = "C:\\Temp\\a.png";

fn copy(number: u32) -> PathBuf {
    PathBuf::from(format!("C:\\H\\shelf\\a ({number}).png"))
}

fn paths(record: &ShelfRecord) -> Vec<(PathBuf, bool)> {
    record.files().map(|file| (file.path.clone(), file.own_copy)).collect()
}

fn left(record: &ShelfRecord) -> Vec<PathBuf> {
    record.left_copies().map(|left| left.path.clone()).collect()
}

/// The numbers of the copies `paths` start.
fn begin(copying: &mut Copying, paths: &[&str]) -> Vec<u64> {
    let paths = paths.iter().map(PathBuf::from).collect();
    copying.begin(paths, &[PathBuf::from("C:\\Temp")], false).into_iter().map(|(number, _)| number).collect()
}

#[test]
fn only_files_of_a_temporary_folder_are_copied_and_each_drop_of_one_is() {
    let mut copying = Copying::default();
    assert_eq!(begin(&mut copying, &[FROM, "C:\\b.png"]), [1]);
    assert!(copying.is(Path::new(FROM)) && !copying.is(Path::new("C:\\b.png")));
    assert_eq!(begin(&mut copying, &[FROM]), [2], "dropped again, copied again");
    copying.fail(1, &Copied::Failed);
    assert!(copying.is(Path::new(FROM)), "the second still is");
    copying.fail(2, &Copied::Failed);
    assert!(!copying.is(Path::new(FROM)));
}

#[test]
fn a_copy_stands_for_its_file_on_the_shelf_or_in_the_undo_and_leaves_with_neither() {
    let from = [PathBuf::from(FROM)];
    let (mut copying, mut record) = (Copying::default(), on(&["C:\\x.txt", FROM]));
    begin(&mut copying, &[FROM]);
    copying.settle(1, copy(1), None).expect("linked").apply(&mut record);
    assert_eq!(paths(&record), [(PathBuf::from("C:\\x.txt"), false), (copy(1), true)], "in its place");
    assert_eq!(copying.settle(1, copy(9), None), None, "settled once");

    let mut record = on(&[FROM]);
    begin(&mut copying, &[FROM]);
    let mut undo = record.links_to(&from);
    copying.take_off(&from);
    ShelfChange::Remove(from.to_vec()).apply(&mut record);
    copying.settle(2, copy(2), Some(&mut undo)).expect("noted").apply(&mut record);
    assert_eq!(left(&record), [copy(2)]);
    let mut undone = record.clone();
    ShelfChange::PutBack(undo.clone()).apply(&mut undone);
    assert_eq!((paths(&undone), left(&undone).len()), (vec![(copy(2), true)], 0));
    assert!(copying.ready(false).is_empty());
    copying.let_go(Some(undo));
    assert!(copying.ready(true).is_empty(), "its removal is still to be saved");
    assert_eq!((copying.ready(false), copying.ready(false)), (vec![copy(2)], Vec::new()));

    begin(&mut copying, &[FROM]);
    copying.take_off(&from);
    copying.let_go(None);
    assert_eq!(copying.settle(3, copy(3), None), Some(ShelfChange::LeaveCopy(copy(3))));
    assert_eq!(copying.ready(false), [copy(3)]);

    begin(&mut copying, &[FROM]);
    copying.take_off(&from);
    copying.put_back();
    assert!(matches!(copying.settle(4, copy(4), None), Some(ShelfChange::LinkCopy { .. })), "undone before it was copied");
}

#[test]
fn two_drops_of_one_path_each_come_to_their_own_copy_wherever_their_link_is() {
    let from = [PathBuf::from(FROM)];
    let (mut copying, mut record) = (Copying::default(), on(&[FROM]));
    begin(&mut copying, &[FROM]);
    begin(&mut copying, &["c:\\temp\\A.PNG"]);
    for (number, copy) in [(1, copy(1)), (2, copy(2))] {
        copying.settle(number, copy, None).expect("linked").apply(&mut record);
    }
    assert_eq!(paths(&record), [(copy(2), true), (copy(1), true)]);

    // The first taken off for good, then dropped again: neither takes the
    // other's place.
    let mut record = on(&[FROM]);
    begin(&mut copying, &[FROM]);
    copying.take_off(&from);
    copying.let_go(Some(record.links_to(&from)));
    ShelfChange::Remove(from.to_vec()).apply(&mut record);
    begin(&mut copying, &[FROM]);
    ShelfChange::Put { paths: from.to_vec(), now: 8 }.apply(&mut record);
    copying.settle(3, copy(3), None).expect("noted").apply(&mut record);
    copying.settle(4, copy(4), None).expect("linked").apply(&mut record);
    assert_eq!((paths(&record), left(&record), copying.ready(false)), (vec![(copy(4), true)], vec![copy(3)], vec![copy(3)]));

    // Both taken off, one copied by then: an undo brings both back.
    let mut record = on(&[FROM]);
    begin(&mut copying, &[FROM]);
    begin(&mut copying, &[FROM]);
    let mut undo = record.links_to(&from);
    copying.take_off(&from);
    ShelfChange::Remove(from.to_vec()).apply(&mut record);
    copying.settle(5, copy(5), Some(&mut undo)).expect("noted").apply(&mut record);
    copying.put_back();
    ShelfChange::PutBack(undo).apply(&mut record);
    copying.settle(6, copy(6), None).expect("linked").apply(&mut record);
    assert_eq!((paths(&record), left(&record)), (vec![(copy(6), true), (copy(5), true)], Vec::new()));
}

#[test]
fn every_file_no_copy_was_kept_of_is_said_and_none_twice() {
    let mut copying = Copying::default();
    begin(&mut copying, &["C:\\Temp\\a", "C:\\Temp\\b", "C:\\Temp\\c", "C:\\Temp\\d", "C:\\Temp\\e"]);
    for (number, copied) in [(1, Copied::Failed), (2, Copied::TooLarge), (3, Copied::Gone), (4, Copied::Folder)] {
        copying.fail(number, &copied);
    }
    copying.take_off(&[PathBuf::from("C:\\Temp\\e")]);
    copying.fail(5, &Copied::Failed);
    let resumed = copying.begin(vec![PathBuf::from("C:\\Temp\\f")], &[PathBuf::from("C:\\Temp")], true);
    copying.fail(resumed[0].0, &Copied::Failed);
    for said in [Notice::NotCopied(2), Notice::TooLarge, Notice::Temporary] {
        assert_eq!(copying.notice(), Some(said));
        copying.said(said);
    }
    assert_eq!(copying.notice(), None);
}

#[test]
fn an_undo_that_is_over_sends_nothing_that_is_not_hexway_s_copy() {
    let mut copying = Copying::default();
    let record = on(&["C:\\Temp\\a.png", "C:\\b.png"]);
    copying.let_go(Some(record.links_to(&["C:\\Temp\\a.png", "C:\\b.png"].map(PathBuf::from))));
    copying.let_go(None);
    assert!(copying.ready(false).is_empty());
}

#[test]
fn every_end_of_an_undo_and_every_answer_of_the_file_sees_to_what_left() {
    let content = include_str!("content.rs");
    assert!(body(content, "fn end_undo(").contains("self.copying.let_go(self.taken_off.take());"));
    in_order(body(content, "fn close_notice("), &["self.taken_off.is_some()", "self.end_undo();"]);
    in_order(body(include_str!("card.rs"), "fn close_shelf_card("), &["self.shelf.close_notice();", "self.clear_away_copies();"]);
    in_order(body(SAVING, "fn put_on_shelf("), &["self.change_shelf(", "self.shelf.end_undo();"]);
    in_order(body(SAVING, "fn take_off_shelf("), &["self.shelf.end_undo();", "self.shelf.taken_off = Some("]);
    in_order(body(SAVING, "fn drain_shelf_saves("), &["kept.hear(", "self.clear_away_copies();"]);
    let sources = [SAVING, content, include_str!("bring.rs"), include_str!("card.rs"), include_str!("receiving.rs")];
    let dropped: usize = sources.iter().map(|source| source.matches("taken_off = None").count() + source.matches("taken_off) = (None").count()).sum();
    assert_eq!(dropped, 0, "an undo ends in one way");
    in_order(body(COPYING, "fn clear_away_copies("), &["is_sending()", "copying.ready(on_its_way)", "self.ask_to_let_go(copies);"]);
    in_order(body(include_str!("stand.rs"), "fn follow_notch("), &["self.show_shelf();", "self.sweep_shelf_copies();"]);
    in_order(body(SAVING, "fn drain_shelf_saves("), &["kept.hear(", "self.sweep_shelf_copies();"]);
    in_order(body(COPYING, "fn sweep_shelf_copies("), &["kept().unread", "left_copies()", "self.ask_to_let_go(left);", "self.shelf.paths()", "self.copy_those_that_go(paths, Vec::new(), true);"]);
    in_order(body(SAVING, "fn take_off_shelf("), &["self.shelf.end_undo();", "copying.take_off(&paths);", "ShelfChange::Remove(paths)"]);
    in_order(body(SAVING, "fn undo_on_shelf("), &["copying.put_back();", "ShelfChange::PutBack(links)"]);
    in_order(body(include_str!("bring.rs"), "fn drain_shelf_files("), &["pasted_paths(pasted)", "self.hold_and_bring(pasted);", "Ok(paths) => self.hold_and_bring("]);
    in_order(body(include_str!("../quit_stops.rs"), "fn drop(&mut self)"), &["self.workers.signal_stops();", "self.workers.finish_by(&mut budget);", "self.link_last_copies(deadline);"]);
    assert!(!COPYING.contains("recycle") && !COPYING.contains("std::fs"), "no file is touched on this thread");
}
