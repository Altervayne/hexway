//! The shelf's file on a throwaway folder: what a fault, another writer and a
//! failed save leave of it.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::{ShelfChange, ShelfStore, default_shelf_copies_folder, default_shelf_path};
use crate::config::scratch::ScratchDirectory;

const NOON: i64 = 1_794_560_400;
const GOOD: &[u8] = b"[item.1]\r\nkind = file\r\npath = C:\\a.txt\r\n";

fn open(path: &Path) -> ShelfStore {
    let (store, fault) = ShelfStore::open(Some(path.to_path_buf()));
    assert_eq!(fault, None);
    store
}

fn paths(store: &ShelfStore) -> Vec<String> {
    store.record().files().map(|file| file.path.display().to_string()).collect()
}

fn put(store: &mut ShelfStore, path: &str) -> Result<(), String> {
    store.change(ShelfChange::Put { paths: vec![PathBuf::from(path)], now: NOON }).map(drop)
}

/// The file at `path` held by another program, which lets nobody read it.
fn held(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new().read(true).write(true).share_mode(0).open(path).expect("held")
}

#[test]
fn an_empty_shelf_writes_nothing_and_a_link_put_on_it_is_there_at_the_next_start() {
    let folder = ScratchDirectory::new("shelf_round_trip");
    let path = folder.path.join("Local").join("shelf.ini");
    let mut store = open(&path);
    assert!(paths(&store).is_empty() && !path.exists());
    put(&mut store, r"C:\a.txt").expect("saved");
    put(&mut store, r"D:\b").expect("saved");
    assert_eq!(paths(&open(&path)), [r"D:\b", r"C:\a.txt"]);
    let left: Vec<_> = std::fs::read_dir(path.parent().expect("a folder")).expect("listed").collect();
    assert_eq!(left.len(), 1, "no temporary file stays");
}

#[test]
fn a_damaged_file_is_set_aside_whole_and_what_reads_of_it_stays_on_the_shelf() {
    let folder = ScratchDirectory::new("shelf_damaged");
    let cases: [(&[u8], usize); 3] = [(b"[item.1]\r\nkind = file\r\npath = C:\\a.txt\r\n[item.2\r\n", 1), (&[0; 64], 0), (b"\xFF\xFE\x00\xD8", 0)];
    for (index, (bytes, kept)) in cases.into_iter().enumerate() {
        let path = folder.write("shelf.ini", bytes);
        let store = open(&path);
        assert_eq!(store.record().files().count(), kept, "{index}");
        let aside = folder.path.join(format!("shelf.damaged-{}.ini", index + 1));
        assert_eq!(std::fs::read(&aside).expect("set aside"), bytes, "{index}: as it was");
        assert_eq!(paths(&open(&path)).len(), kept, "{index}: the new file reads whole");
    }
}

#[test]
fn a_file_another_writer_changed_takes_the_change_on_top_of_theirs() {
    let folder = ScratchDirectory::new("shelf_changed");
    let path = folder.write("shelf.ini", b"");
    let mut store = open(&path);
    folder.write("shelf.ini", GOOD);
    put(&mut store, r"C:\b.txt").expect("saved");
    assert_eq!(paths(&store), [r"C:\b.txt", r"C:\a.txt"]);
}

#[test]
fn an_undo_and_a_removal_leave_what_another_writer_put_in_the_file() {
    let folder = ScratchDirectory::new("shelf_undo_beside");
    let path = folder.write("shelf.ini", GOOD);
    let mut store = open(&path);
    let shown = vec![PathBuf::from(r"C:\a.txt")];
    let taken = store.record().links_to(&shown);
    let theirs = b"[item.1]\r\nkind = file\r\npath = C:\\theirs.txt\r\ncolor = red\r\n[item.2]\r\nkind = file\r\npath = C:\\a.txt\r\n";
    folder.write("shelf.ini", theirs);
    store.change(ShelfChange::Remove(shown)).expect("saved");
    assert_eq!(paths(&open(&path)), [r"C:\theirs.txt"], "not seen, so not cleared");
    store.change(ShelfChange::PutBack(taken)).expect("saved");
    assert_eq!(paths(&open(&path)), [r"C:\a.txt", r"C:\theirs.txt"]);
    assert!(std::fs::read_to_string(&path).expect("read").contains("color = red"));
}

#[test]
fn a_save_that_fails_leaves_the_file_as_it_was_and_goes_with_the_next() {
    let folder = ScratchDirectory::new("shelf_read_only");
    let path = folder.write("shelf.ini", GOOD);
    let mut store = open(&path);
    let lock = |locked: bool| {
        let mut permissions = std::fs::metadata(&path).expect("read").permissions();
        permissions.set_readonly(locked);
        std::fs::set_permissions(&path, permissions).expect("set");
    };
    lock(true);
    let refused = put(&mut store, r"C:\b.txt");
    lock(false);
    assert!(refused.is_err());
    assert_eq!(paths(&store), [r"C:\b.txt", r"C:\a.txt"], "still on the shelf that shows");
    assert_eq!(std::fs::read(&path).expect("read"), GOOD);
    put(&mut store, r"C:\c.txt").expect("saved");
    assert_eq!(paths(&open(&path)), [r"C:\c.txt", r"C:\b.txt", r"C:\a.txt"]);
}

#[test]
fn a_file_held_at_the_start_is_read_at_the_next_change_and_never_written_over_unread() {
    let folder = ScratchDirectory::new("shelf_held");
    let path = folder.write("shelf.ini", GOOD);
    let holder = held(&path);
    let (mut store, fault) = ShelfStore::open(Some(path.clone()));
    assert!(fault.is_some() && paths(&store).is_empty());
    assert!(put(&mut store, r"C:\b.txt").is_err(), "still held");
    assert_eq!(paths(&store), [r"C:\b.txt"]);
    drop(holder);
    assert_eq!(std::fs::read(&path).expect("read"), GOOD);
    put(&mut store, r"C:\c.txt").expect("saved");
    assert_eq!(paths(&store), [r"C:\c.txt", r"C:\b.txt", r"C:\a.txt"]);
    assert_eq!(paths(&open(&path)), paths(&store));
}

#[test]
fn a_shelf_file_that_cannot_be_read_is_never_written_over() {
    let folder = ScratchDirectory::new("shelf_unreadable");
    let path = folder.path.join("shelf.ini");
    std::fs::create_dir(&path).expect("a folder in its place");
    let (mut store, fault) = ShelfStore::open(Some(path.clone()));
    assert!(fault.is_some());
    assert!(put(&mut store, r"C:\a.txt").is_err());
    assert!(path.is_dir() && paths(&store).len() == 1, "kept in memory");
}

/// Uninstalling with the settings sends the folder they are both in to the
/// Recycle Bin whole, and keeping the settings keeps it.
#[test]
fn hexway_s_copies_lie_beside_the_shelf_s_file_and_go_or_stay_with_it() {
    let (file, folder) = (default_shelf_path().expect("a path"), default_shelf_copies_folder().expect("a folder"));
    assert_eq!((file.parent(), folder.file_name()), (folder.parent(), Some("shelf".as_ref())));
    let uninstall = include_str!("../../app/uninstall/system_hands.rs");
    assert!(uninstall.contains("const SPARING_FOLDERS: [&str; 2] = [HEXSPAN_FILE.folder, HEXBOARD_FILE.folder];"));
}
