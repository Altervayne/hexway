//! Copies in and out of a throwaway folder, a stand-in taking the Recycle
//! Bin's place: what is sent there, and all that never is.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

// -- Crate Imports --
use super::{Copied, Copies, CopyAnswer, CopyAsk, Quit, ToKeep, copy_mark};
use crate::config::scratch::ScratchDirectory;
use crate::config::{ShelfChange, ShelfStore};
use crate::platform::Recycling;

pub(super) const NOON: i64 = 1_794_560_400;

/// A shelf on a throwaway folder: its file, its copies and what was binned.
pub(super) struct Shelf {
    pub(super) scratch: ScratchDirectory,
    pub(super) file: PathBuf,
    pub(super) folder: PathBuf,
}

pub(super) type Store = Arc<Mutex<ShelfStore>>;

/// Stands in for the Recycle Bin: a file sent there is moved into `bin`.
fn binned(bin: PathBuf) -> impl FnMut(&Path) -> Recycling {
    move |path| {
        std::fs::create_dir_all(&bin).expect("a bin");
        std::fs::rename(path, bin.join(path.file_name().expect("a name"))).expect("sent");
        Recycling::Recycled
    }
}

impl Shelf {
    pub(super) fn new(name: &str) -> Shelf {
        let scratch = ScratchDirectory::new(name);
        let (file, folder) = (scratch.path.join("shelf.ini"), scratch.path.join("shelf"));
        Shelf { scratch, file, folder }
    }

    /// Another Hexway over the same files.
    pub(super) fn hexway(&self) -> (Copies<impl FnMut(&Path) -> Recycling>, Store) {
        let (store, fault) = ShelfStore::open(Some(self.file.clone()));
        assert_eq!(fault, None);
        let copies = Copies::over(self.folder.clone(), binned(self.scratch.path.join("bin")));
        (copies, Arc::new(Mutex::new(store.marking(copy_mark))))
    }

    pub(super) fn sent(&self) -> Vec<String> {
        names(&self.scratch.path.join("bin"))
    }
}

pub(super) fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder).into_iter().flatten().map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

pub(super) fn change(store: &Store, change: ShelfChange) {
    store.lock().expect("a store").change(change).expect("saved");
}

pub(super) fn to_keep(path: &Path, resumed: bool) -> ToKeep {
    ToKeep { number: 7, path: path.to_path_buf(), held: None, resumed }
}

/// What comes of copying the file at `path`.
pub(super) fn kept<Bin: FnMut(&Path) -> Recycling>((copies, store): (&mut Copies<Bin>, &Store), path: &Path, quit: &Quit) -> Copied {
    match copies.serve(CopyAsk::Keep(to_keep(path, false), Arc::clone(store)), quit) {
        CopyAnswer::Kept(7, copied) => copied,
        other => panic!("{other:?}"),
    }
}

/// Drop a file named `name` that its program deletes, and have it copied.
pub(super) fn dropped<Bin: FnMut(&Path) -> Recycling>(shelf: &Shelf, (copies, store): (&mut Copies<Bin>, &Store), name: &str) -> PathBuf {
    let path = shelf.scratch.write(name, name.as_bytes());
    change(store, ShelfChange::Put { paths: vec![path.clone()], now: NOON });
    let Copied::Kept(copy) = kept((copies, store), &path, &Quit::default()) else {
        panic!("not copied");
    };
    std::fs::remove_file(&path).expect("its program deletes it");
    change(store, ShelfChange::LinkCopy { from: path, copy: copy.clone(), again: false });
    copy
}

pub(super) fn let_go<Bin: FnMut(&Path) -> Recycling>(copies: &mut Copies<Bin>, store: &Store, paths: &[&PathBuf]) -> Vec<PathBuf> {
    let paths = paths.iter().map(|path| (*path).clone()).collect();
    match copies.serve(CopyAsk::LetGo(paths, Arc::clone(store)), &Quit::default()) {
        CopyAnswer::LetGo(gone) => gone,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_dropped_file_outlives_its_program_and_goes_to_the_bin_only_once_it_left_the_shelf() {
    let shelf = Shelf::new("shelf_copies_round");
    let (mut copies, store) = shelf.hexway();
    let copy = dropped(&shelf, (&mut copies, &store), "photo.png");
    let on_shelf = |store: &Store| store.lock().expect("a store").record().files().map(|file| (file.path.clone(), file.own_copy)).collect::<Vec<_>>();
    assert_eq!(on_shelf(&shelf.hexway().1), [(copy.clone(), true)], "at the next start too");
    assert!(let_go(&mut copies, &store, &[&copy]).is_empty(), "on the shelf");
    let links = store.lock().expect("a store").record().links_to(std::slice::from_ref(&copy));
    change(&store, ShelfChange::Remove(vec![copy.clone()]));
    change(&store, ShelfChange::PutBack(links));
    assert!(let_go(&mut copies, &store, &[&copy]).is_empty(), "an undo brought it back");
    change(&store, ShelfChange::Remove(vec![copy.clone()]));
    assert_eq!(let_go(&mut copies, &store, &[&copy]), std::slice::from_ref(&copy));
    assert_eq!((names(&shelf.folder), shelf.sent()), (Vec::new(), vec!["photo.png".to_owned()]));
    change(&store, ShelfChange::Forget(vec![copy]));
    assert!(!std::fs::read_to_string(&shelf.file).expect("read").contains("photo"), "nothing is left to say");
}

#[test]
fn what_an_earlier_run_could_not_clear_away_is_and_a_file_nothing_names_stays() {
    let shelf = Shelf::new("shelf_copies_sweep");
    let copy = {
        let (mut copies, store) = shelf.hexway();
        let copy = dropped(&shelf, (&mut copies, &store), "a.txt");
        change(&store, ShelfChange::Remove(vec![copy.clone()]));
        copy
    };
    let orphan = shelf.folder.join("orphan.txt");
    std::fs::write(&orphan, b"?").expect("a file");
    let (mut copies, store) = shelf.hexway();
    let left: Vec<PathBuf> = store.lock().expect("a store").record().left_copies().map(|left| left.path.clone()).collect();
    assert_eq!(left, std::slice::from_ref(&copy));
    assert_eq!(let_go(&mut copies, &store, &[&copy, &orphan]), [copy]);
    assert_eq!((names(&shelf.folder), shelf.sent()), (vec!["orphan.txt".to_owned()], vec!["a.txt".to_owned()]));
}

#[test]
fn only_one_of_two_hexways_clears_copies_away() {
    let shelf = Shelf::new("shelf_copies_two");
    let (mut first, store) = shelf.hexway();
    let copy = dropped(&shelf, (&mut first, &store), "a.txt");
    let links = store.lock().expect("a store").record().links_to(std::slice::from_ref(&copy));
    change(&store, ShelfChange::Remove(vec![copy.clone()]));
    let (mut second, theirs) = shelf.hexway();
    assert!(let_go(&mut second, &theirs, &[&copy]).is_empty() && copy.exists(), "the first can still bring it back");
    change(&store, ShelfChange::PutBack(links));
    drop(first);
    assert!(let_go(&mut second, &theirs, &[&copy]).is_empty() && copy.exists(), "read afresh: it is back on the shelf");
}

#[test]
fn a_damaged_or_missing_record_and_one_that_waits_to_be_saved_send_nothing() {
    let shelf = Shelf::new("shelf_copies_damaged");
    let (mut copies, store) = shelf.hexway();
    let copy = dropped(&shelf, (&mut copies, &store), "a.txt");
    change(&store, ShelfChange::Remove(vec![copy.clone()]));
    let good = std::fs::read_to_string(&shelf.file).expect("read");
    let still_there = |copies: &mut Copies<_>, why: &str| {
        assert!(let_go(copies, &store, &[&copy]).is_empty() && copy.exists(), "{why}");
    };
    std::fs::write(&shelf.file, format!("{good}[item.9\r\nkind = file\r\n")).expect("damaged");
    still_there(&mut copies, "a broken part");
    let (after, fault) = ShelfStore::open(Some(shelf.file.clone()));
    assert!(fault.is_none() && after.record().left_copies().next().is_none(), "nor at any later start");
    std::fs::write(&shelf.file, format!("{good}\r\n[item.9]\r\nkind = stack\r\nfiles = A.txt, b.txt\r\n")).expect("newer");
    still_there(&mut copies, "a newer Hexway's item may name it");
    std::fs::remove_file(&shelf.file).expect("gone");
    still_there(&mut copies, "no file");
    std::fs::write(&shelf.file, &good).expect("back");
    let mut permissions = std::fs::metadata(&shelf.file).expect("read").permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&shelf.file, permissions.clone()).expect("held");
    let unsaved = store.lock().expect("a store").change(ShelfChange::Put { paths: vec![copy.clone()], now: NOON });
    #[expect(clippy::permissions_set_readonly_false, reason = "a throwaway file")]
    permissions.set_readonly(false);
    std::fs::set_permissions(&shelf.file, permissions).expect("free");
    assert!(unsaved.is_err());
    still_there(&mut copies, "a change waits");
}

#[test]
fn a_record_that_marks_someone_else_s_file_has_nothing_of_it_sent() {
    let shelf = Shelf::new("shelf_copies_forged");
    let (mut copies, store) = shelf.hexway();
    dropped(&shelf, (&mut copies, &store), "a.txt");
    let theirs = shelf.scratch.write("theirs.txt", b"theirs");
    std::fs::write(&shelf.file, format!("[item.1]\r\nkind = left_copy\r\npath = {0}\r\nmark = {2}\r\n[item.2]\r\nkind = left_copy\r\npath = {1}\\..\\theirs.txt\r\nmark = {2}\r\n", theirs.display(), shelf.folder.display(), copy_mark(&theirs).expect("a mark"))).expect("written");
    assert!(let_go(&mut copies, &store, &[&theirs, &shelf.folder.join("..\\theirs.txt")]).is_empty());
    assert!(theirs.exists() && shelf.sent().is_empty());
}
