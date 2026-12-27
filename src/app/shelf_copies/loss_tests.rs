//! Every moment between a drop and the Recycle Bin at which a copy could be
//! lost, or another file taken for it: a quit, a crash, a file still being
//! written, a name used before, a shelf's file that is gone.

// -- Std Imports --
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

// -- Crate Imports --
use super::shelf_copies_tests::{NOON, Shelf, Store, change, dropped, kept, let_go, names, to_keep};
use super::{Copied, Copies, CopyAnswer, CopyAsk, FINISH_WITHIN, Quit};
use crate::config::ShelfChange;

fn asked(quit: Instant) -> Quit {
    Quit(Arc::new(quit.into()))
}

#[test]
fn a_small_copy_asked_for_before_a_quit_finishes_and_one_past_its_moment_leaves_nothing() {
    let shelf = Shelf::new("shelf_copies_quit");
    let (mut copies, store) = shelf.hexway();
    let path = shelf.scratch.write("a.txt", b"small");
    let past = Instant::now().checked_sub(FINISH_WITHIN).expect("a while ago");
    assert_eq!(kept((&mut copies, &store), &path, &asked(past)), Copied::Failed);
    assert!(names(&shelf.folder).is_empty() && path.exists());
    assert_eq!(kept((&mut copies, &store), &path, &asked(Instant::now())), Copied::Kept(shelf.folder.join("a.txt")));
}

#[test]
fn a_running_worker_copies_all_it_was_asked_before_a_quit_and_ends() {
    let shelf = Shelf::new("shelf_copies_worker");
    let (_, store) = shelf.hexway();
    let mut copier = super::ShelfCopier::spawn(shelf.folder.clone(), || {}).expect("started");
    for name in ["a.txt", "b.txt", "c.txt"] {
        let path = shelf.scratch.write(name, b"small");
        assert!(copier.ask(CopyAsk::Keep(to_keep(&path, false), Arc::clone(&store))));
    }
    copier.signal_stop();
    assert!(copier.finish_by(Instant::now() + std::time::Duration::from_secs(30)));
    let copied = copier.answers().into_iter().filter(|answer| matches!(answer, CopyAnswer::Kept(7, Copied::Kept(_)))).count();
    assert_eq!((copied, names(&shelf.folder).len()), (3, 3));
}

#[test]
fn what_an_earlier_run_left_to_copy_is_copied_by_one_hexway_and_a_file_gone_says_nothing() {
    let shelf = Shelf::new("shelf_copies_resumed");
    let ((mut first, store), (mut second, theirs)) = (shelf.hexway(), shelf.hexway());
    let path = shelf.scratch.write("a.txt", b"a");
    let serve = |copies: &mut Copies<_>, store: &Store, path: &Path| copies.serve(CopyAsk::Keep(to_keep(path, true), Arc::clone(store)), &Quit::default());
    assert_eq!(serve(&mut first, &store, &path), CopyAnswer::Kept(7, Copied::Kept(shelf.folder.join("a.txt"))));
    assert_eq!(serve(&mut first, &store, &shelf.scratch.path.join("gone")), CopyAnswer::Kept(7, Copied::Gone));
    assert_eq!(second.serve(CopyAsk::Keep(to_keep(&path, true), theirs), &Quit::default()), CopyAnswer::Kept(7, Copied::Gone));
    assert_eq!(names(&shelf.folder), ["a.txt"]);
}

#[test]
fn a_file_still_being_written_is_waited_for_and_never_kept_in_part() {
    let shelf = Shelf::new("shelf_copies_written");
    let (mut copies, store) = shelf.hexway();
    let path = shelf.scratch.path.join("half.bin");
    let mut writer = std::fs::File::create(&path).expect("theirs");
    writer.write_all(b"the first half").expect("written");
    assert_eq!(kept((&mut copies, &store), &path, &Quit::default()), Copied::Failed, "it never ended");
    assert!(names(&shelf.folder).is_empty() && path.exists());
    let ending = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(400));
        writer.write_all(b", and the second").expect("written");
    });
    let Copied::Kept(copy) = kept((&mut copies, &store), &path, &Quit::default()) else {
        panic!("it ended in time");
    };
    ending.join().expect("ended");
    assert_eq!(std::fs::read(copy).expect("read"), b"the first half, and the second");
}

#[test]
fn an_old_removal_never_bins_a_newer_file_and_its_name_is_not_given_again() {
    let shelf = Shelf::new("shelf_copies_names");
    let (mut copies, store) = shelf.hexway();
    let old = dropped(&shelf, (&mut copies, &store), "a.txt");
    change(&store, ShelfChange::Remove(vec![old.clone()]));
    std::fs::remove_file(&old).expect("gone from the folder");
    let (mut later, store) = shelf.hexway();
    let given = |copies: &mut Copies<_>, store: &Store| kept((copies, store), &shelf.scratch.write("a.txt", b"another"), &Quit::default());
    assert_eq!(given(&mut copies, &store), Copied::Kept(shelf.folder.join("a (2).txt")));
    assert_eq!(given(&mut later, &store), Copied::Kept(shelf.folder.join("a (3).txt")), "nor by a later run");
    // Another program puts a file in its place.
    std::fs::write(&old, b"theirs").expect("written");
    drop(copies);
    assert!(let_go(&mut later, &store, &[&old]).is_empty() && old.exists() && shelf.sent().is_empty());
    std::fs::remove_file(&old).expect("gone again");
    assert_eq!(let_go(&mut later, &store, &[&old]), std::slice::from_ref(&old), "nothing is left of it");
    change(&store, ShelfChange::Forget(vec![old.clone()]));
    let (_, fresh) = shelf.hexway();
    assert!(!fresh.lock().expect("a store").names_copy(&old));
}

#[test]
fn a_copy_on_the_shelf_by_another_spelling_is_not_sent() {
    let shelf = Shelf::new("shelf_copies_spelling");
    let (mut copies, store) = shelf.hexway();
    let copy = dropped(&shelf, (&mut copies, &store), "a.txt");
    let other = PathBuf::from(format!(r"\\?\{}", copy.display()));
    change(&store, ShelfChange::Put { paths: vec![other.clone()], now: NOON });
    change(&store, ShelfChange::Remove(vec![copy.clone()]));
    assert!(let_go(&mut copies, &store, &[&copy]).is_empty() && copy.exists());
    change(&store, ShelfChange::Remove(vec![other]));
    assert_eq!(let_go(&mut copies, &store, &[&copy]), [copy]);
}

#[test]
fn a_copy_that_came_while_the_shelf_s_file_was_lost_stays() {
    let shelf = Shelf::new("shelf_copies_lost");
    let (mut copies, store) = shelf.hexway();
    let path = shelf.scratch.write("a.txt", b"a");
    change(&store, ShelfChange::Put { paths: vec![path.clone()], now: NOON });
    let Copied::Kept(copy) = kept((&mut copies, &store), &path, &Quit::default()) else {
        panic!("not copied");
    };
    std::fs::remove_file(&shelf.file).expect("lost");
    change(&store, ShelfChange::Several(vec![ShelfChange::LinkCopy { from: path, copy: copy.clone(), again: false }]));
    let (mut later, store) = shelf.hexway();
    assert!(store.lock().expect("a store").record().left_copies().next().is_none());
    drop(copies);
    assert!(let_go(&mut later, &store, &[&copy]).is_empty() && copy.exists());
}

#[test]
fn what_a_crash_left_half_way_is_removed_by_the_hexway_that_holds_the_folder_alone() {
    let shelf = Shelf::new("shelf_copies_partials");
    std::fs::create_dir_all(shelf.folder.join("9-9.hexway-partial")).expect("folders");
    for name in ["12-0.hexway-partial", "photo.hexway-partial", "-1.hexway-partial", "12-0.hexway-partial.txt"] {
        std::fs::write(shelf.folder.join(name), b"half").expect("a file");
    }
    let (mut first, store) = shelf.hexway();
    assert!(let_go(&mut first, &store, &[]).is_empty());
    let left = ["-1.hexway-partial", "12-0.hexway-partial.txt", "9-9.hexway-partial", "photo.hexway-partial"];
    assert_eq!(names(&shelf.folder), left, "nothing but what it names itself");
    std::fs::write(shelf.folder.join("13-0.hexway-partial"), b"half").expect("a file");
    let (mut second, theirs) = shelf.hexway();
    let_go(&mut second, &theirs, &[]);
    assert_eq!(names(&shelf.folder).len(), 5, "not while another holds it");
}
