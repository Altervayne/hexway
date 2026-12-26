//! Clearing everything: each kind of file the store makes goes, whatever its
//! key says, and nothing else does, neither beside them nor behind a link.

use super::test_store::{KEYS, NOW, TestKeys, damage, files_under, folder, formats, ingest, item, listed, store, store_with};
use super::{ClearLeft, HistoryStore, StoreCondition, StoreError};
use crate::config::scratch::ScratchDirectory;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

const OTHER: TestKeys = TestKeys { account: 2, ..KEYS };
// Another program's handle that lets the file be read but not deleted.
const SHARE_READ: u32 = 1;

/// The path of `name` in Hexboard's folder, its parts split by `/`.
fn beside(scratch: &ScratchDirectory, name: &str) -> std::path::PathBuf {
    name.split('/').fold(scratch.path.join("Hexboard"), |path, part| path.join(part))
}

/// The names in Hexboard's folder.
fn left(scratch: &ScratchDirectory) -> Vec<String> {
    let entries = std::fs::read_dir(scratch.path.join("Hexboard")).unwrap();
    let mut names: Vec<String> = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

/// Three stores: two moved aside on one day, then the one in use.
fn with_stores_aside(scratch: &ScratchDirectory) -> HistoryStore {
    for (account, used) in [(1, 1), (2, 2)] {
        ingest(&mut store_with(scratch, TestKeys { account, ..KEYS }), used);
    }
    let mut last = store_with(scratch, TestKeys { account: 3, ..KEYS });
    ingest(&mut last, 3);
    assert_eq!(left(scratch), ["store", "store.lock", "store.unreadable-20261220", "store.unreadable-20261220-2"]);
    last
}

fn junction(link: &Path, target: &Path) {
    let mut make = std::process::Command::new("cmd");
    make.args(["/c", "mklink", "/J"]).arg(link).arg(target).stdout(std::process::Stdio::null());
    assert!(make.status().expect("cmd runs").success());
}

#[test]
fn a_store_whose_key_is_lost_is_deleted_and_not_moved_aside() {
    for missing in [false, true] {
        let scratch = ScratchDirectory::new("hexboard_clear_lost");
        ingest(&mut store(&scratch), 1);
        if missing {
            std::fs::remove_file(folder(&scratch).join("key.hbk")).unwrap();
        }
        let mut other = store_with(&scratch, OTHER);
        assert_eq!(other.load(NOW).condition, StoreCondition::KeyLost);
        assert_eq!(other.clear_everything().unwrap().files_left, 0);
        assert_eq!(left(&scratch), ["store", "store.lock"]);
        assert_eq!(files_under(&folder(&scratch)).len(), 2, "a new key and an empty index");
        ingest(&mut other, 2);
        assert_eq!(listed(&mut store_with(&scratch, OTHER)), [2]);
    }
}

#[test]
fn every_kind_of_file_set_aside_goes() {
    let scratch = ScratchDirectory::new("hexboard_clear_aside");
    let mut last = with_stores_aside(&scratch);
    let names = [
        "key.hbk.bad", "key.hbk.bad-2", "key.hbk.bad-1000", "index.hbx.bad", "index.hbx.bad-3", "items/00000000000000aa.bad",
        "items/00000000000000ab.hbi", "tmp/key.hbk.tmp", "tmp/key.hbk.bad.tmp", "tmp/index.hbx.tmp", "tmp/00000000000000ac.hbi.tmp",
    ];
    for store in [folder(&scratch), beside(&scratch, "store.unreadable-20261220")] {
        for name in names {
            std::fs::write(store.join(name), b"sealed").unwrap();
        }
    }
    assert_eq!(last.clear_everything().unwrap().files_left, 0);
    assert_eq!(left(&scratch), ["store", "store.lock"]);
    let kept: Vec<String> = files_under(&folder(&scratch)).into_iter().map(|(name, _)| name).collect();
    assert_eq!(kept, ["index.hbx", "key.hbk"]);
}

#[test]
fn files_and_folders_the_store_did_not_name_stay() {
    let scratch = ScratchDirectory::new("hexboard_clear_strangers");
    let mut last = with_stores_aside(&scratch);
    let mut strangers = Vec::new();
    let in_a_store = [
        "notes.txt", "key.hbk.bad.txt", "key.hbk.bad-1", "key.hbk.bad-02", "key.hbk.bad-1001", "index.hbx.badly",
        "items/photo.hbi", "items/00000000000000AA.hbi", "items/00000000000000aa.bad-2", "tmp/notes.tmp", "tmp/key.hbk",
    ];
    for store in ["store", "store.unreadable-20261220"] {
        strangers.extend(in_a_store.map(|name| format!("{store}/{name}")));
    }
    // Stores by the look of them, each with a key inside.
    let folders = [
        "store.unreadable-2026122", "store.unreadable-20261220-1", "store.unreadable-20261220-x", "store.unreadable-202612201",
        "store.unreadable-2026122a", "store.unreadable", "store2.unreadable-20261220", "backups",
    ];
    strangers.extend(folders.map(|name| format!("{name}/key.hbk")));
    // A file by the name of a store.
    strangers.extend(["state.ini", "store.unreadable-20261221"].map(str::to_owned));
    for name in &strangers {
        let path = beside(&scratch, name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"mine").unwrap();
    }
    assert_eq!(last.clear_everything().unwrap().files_left, 0);
    let mut expected = strangers;
    expected.extend(["store/index.hbx", "store/key.hbk", "store.lock"].map(str::to_owned));
    expected.sort();
    let kept: Vec<String> = files_under(&scratch.path.join("Hexboard")).into_iter().map(|(name, _)| name).collect();
    assert_eq!(kept, expected);
}

#[test]
fn what_another_program_holds_is_counted_and_goes_the_next_time() {
    let scratch = ScratchDirectory::new("hexboard_clear_counted");
    let mut last = with_stores_aside(&scratch);
    let damaged = folder(&scratch).join("key.hbk.bad");
    std::fs::write(&damaged, b"sealed").unwrap();
    std::fs::write(folder(&scratch).join("tmp/key.hbk.bad.tmp"), b"sealed").unwrap();
    let held = [
        damaged,
        folder(&scratch).join("tmp").join("key.hbk.bad.tmp"),
        beside(&scratch, "store.unreadable-20261220").join("key.hbk"),
        beside(&scratch, "store.unreadable-20261220-2").join("index.hbx"),
    ]
    .map(|path| std::fs::OpenOptions::new().read(true).share_mode(SHARE_READ).open(path).unwrap());
    assert_eq!(last.clear_everything().unwrap().files_left, 4);
    drop(held);
    assert_eq!(last.clear_everything().unwrap().files_left, 0);
    assert_eq!(left(&scratch), ["store", "store.lock"]);
}

/// The file at `path` held open, so that it is neither deleted nor replaced.
fn hold(path: &Path) -> std::fs::File {
    std::fs::OpenOptions::new().read(true).share_mode(SHARE_READ).open(path).unwrap()
}

#[test]
fn a_clear_that_stops_half_way_says_what_is_left() {
    let scratch = ScratchDirectory::new("hexboard_clear_in_part");
    let mut last = store(&scratch);
    let left = |cleared: Result<super::Contents, StoreError>| match cleared {
        Err(StoreError::ClearedInPart(left)) => left,
        other => panic!("{:?}", other.map(|contents| contents.files_left)),
    };
    let files = |scratch: &ScratchDirectory| files_under(&folder(scratch)).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
    let (index, key) = (folder(&scratch).join("index.hbx"), folder(&scratch).join("key.hbk"));
    ingest(&mut last, 1);
    let held = hold(&index);
    assert_eq!(left(last.clear_items(NOW)), ClearLeft::List);
    drop(held);
    assert_eq!((files(&scratch), listed(&mut last)), (vec!["index.hbx".to_owned(), "key.hbk".to_owned()], vec![]));

    ingest(&mut last, 2);
    let held = hold(&index);
    assert_eq!(left(last.clear_everything()), ClearLeft::ListAndKey);
    drop(held);
    ingest(&mut last, 3);
    let blob = files_under(&folder(&scratch)).into_iter().map(|(name, _)| name).find(|name| name.ends_with(".hbi")).unwrap();
    let held = [hold(&index), hold(&beside(&scratch, &format!("store/{blob}")))];
    assert_eq!(left(last.clear_everything()), ClearLeft::Items);
    drop(held);
    let held = hold(&key);
    assert_eq!(left(last.clear_everything()), ClearLeft::Key);
    drop(held);
    assert_eq!(files(&scratch), ["key.hbk"]);
    assert_eq!(last.clear_everything().unwrap().files_left, 0);
}

#[test]
fn a_junction_among_the_stores_aside_is_counted_and_never_entered() {
    let scratch = ScratchDirectory::new("hexboard_clear_junction");
    let elsewhere = ScratchDirectory::new("hexboard_clear_junction_target");
    let mut last = with_stores_aside(&scratch);
    // A whole store elsewhere, whose every name is one this store gives.
    ingest(&mut store(&elsewhere), 9);
    std::fs::write(folder(&elsewhere).join("key.hbk.bad"), b"sealed").unwrap();
    let before = files_under(&elsewhere.path);
    let whole = beside(&scratch, "store.unreadable-20261221");
    let items = beside(&scratch, "store.unreadable-20261220").join("items");
    std::fs::remove_dir_all(&items).unwrap();
    junction(&whole, &folder(&elsewhere));
    junction(&items, &folder(&elsewhere).join("items"));

    let cleared = last.clear_everything().unwrap();
    assert_eq!(files_under(&elsewhere.path), before);
    assert_eq!(cleared.files_left, 2);
    assert!(whole.symlink_metadata().is_ok() && items.symlink_metadata().is_ok());
    // Unlinked first, so removing the scratch folder never walks through.
    std::fs::remove_dir(items).unwrap();
    std::fs::remove_dir(whole).unwrap();
}

#[test]
fn a_store_that_is_a_junction_or_holds_one_is_not_cleared() {
    for name in ["store", "store/items", "store/tmp"] {
        let scratch = ScratchDirectory::new("hexboard_clear_linked");
        let elsewhere = ScratchDirectory::new("hexboard_clear_linked_target");
        ingest(&mut store(&scratch), 1);
        let link = beside(&scratch, name);
        let target = elsewhere.path.join("moved");
        std::fs::rename(&link, &target).unwrap();
        junction(&link, &target);
        let before = files_under(&scratch.path);
        assert!(matches!(store(&scratch).clear_everything(), Err(StoreError::Linked)), "{name}");
        assert_eq!(files_under(&scratch.path), before, "{name}");
        std::fs::remove_dir(link).unwrap();
    }
}

#[test]
fn clearing_around_the_pins_leaves_the_stores_aside() {
    let scratch = ScratchDirectory::new("hexboard_clear_unpinned_aside");
    let mut last = with_stores_aside(&scratch);
    damage(&folder(&scratch).join("index.hbx"), 1);
    last.load(NOW);
    last.acknowledge(NOW).unwrap();
    last.add_blob(item(4), None, &formats(4), NOW).unwrap();
    last.clear_unpinned(NOW).unwrap();
    assert_eq!(left(&scratch), ["store", "store.lock", "store.unreadable-20261220", "store.unreadable-20261220-2"]);
    assert_eq!(files_under(&folder(&scratch)).len(), 2);
}
