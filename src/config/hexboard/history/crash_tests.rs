//! Crashes at each step of a write, then what the next run makes of the files
//! left: no half file under an item's name, nothing plain in a temporary one,
//! nothing deleted coming back and nothing listed lost.

use super::CrashPoint;
use super::store_files::{BLOB_EXTENSION, INDEX_NAME, KEY_NAME};
use super::test_store::{
    KEYS, NOW, TestKeys, blob_path, crashed, damage, files_under, files_with_the_secret, folder, formats, ingest, item, listed,
    store, store_with,
};
use crate::config::scratch::ScratchDirectory;

/// The names of the files under the store of `scratch` that end with `end`.
fn ending(scratch: &ScratchDirectory, end: &str) -> usize {
    files_under(&folder(scratch)).iter().filter(|(name, _)| name.ends_with(end)).count()
}

#[test]
fn a_crash_before_any_rename_leaves_a_sealed_temporary_the_next_save_deletes() {
    for kind in [KEY_NAME, INDEX_NAME, BLOB_EXTENSION] {
        let scratch = ScratchDirectory::new("hexboard_crash_first");
        crashed(CrashPoint::BeforeRename(kind), || {
            ingest(&mut store(&scratch), 1);
        });
        assert_eq!(ending(&scratch, ".tmp"), 1, "{kind}");
        assert_eq!(files_with_the_secret(&scratch.path), Vec::<String>::new(), "{kind}");
        assert_eq!(listed(&mut store(&scratch)), Vec::<u64>::new(), "{kind}");
        ingest(&mut store(&scratch), 2);
        assert_eq!(listed(&mut store(&scratch)), [2], "{kind}");
        assert_eq!(ending(&scratch, ".tmp"), 0, "{kind}");
    }
}

#[test]
fn a_crash_during_a_later_add_keeps_the_list_whole() {
    for kind in [BLOB_EXTENSION, INDEX_NAME] {
        let scratch = ScratchDirectory::new("hexboard_crash_later");
        let id = ingest(&mut store(&scratch), 1);
        crashed(CrashPoint::BeforeRename(kind), || {
            ingest(&mut store(&scratch), 2);
        });
        let mut later = store(&scratch);
        assert_eq!(listed(&mut later), [1], "{kind}");
        assert_eq!(later.read_body(id).unwrap(), formats(1));
        // Every file under an item's name is whole.
        for (name, _) in files_under(&folder(&scratch)) {
            if let Some(id) = name.strip_prefix("items/").and_then(|name| name.strip_suffix(".hbi")) {
                assert!(later.read_body(u64::from_str_radix(id, 16).unwrap()).is_ok(), "{name}");
            }
        }
    }
}

#[test]
fn an_item_deleted_before_a_crash_does_not_come_back() {
    for point in [CrashPoint::AfterBlobsDeleted, CrashPoint::BeforeRename(INDEX_NAME)] {
        let scratch = ScratchDirectory::new("hexboard_crash_delete");
        ingest(&mut store(&scratch), 1);
        ingest(&mut store(&scratch), 2);
        crashed(point, || {
            let _ = store(&scratch).save(NOW, |contents| contents.entries.retain(|entry| entry.item.used == 2));
        });
        assert_eq!(listed(&mut store(&scratch)), [2], "{point:?}");
        // Not even when the index is lost after it.
        damage(&folder(&scratch).join(INDEX_NAME), 1);
        assert_eq!(listed(&mut store(&scratch)), [2], "{point:?}");
    }
}

#[test]
fn a_crash_while_clearing_everything_leaves_an_empty_store_that_works() {
    for point in [CrashPoint::AfterBlobsDeleted, CrashPoint::BeforeRename(KEY_NAME), CrashPoint::BeforeRename(INDEX_NAME)] {
        let scratch = ScratchDirectory::new("hexboard_crash_clear");
        ingest(&mut store(&scratch), 1);
        crashed(point, || {
            let _ = store(&scratch).clear_everything();
        });
        assert_eq!(listed(&mut store(&scratch)), Vec::<u64>::new(), "{point:?}");
        ingest(&mut store(&scratch), 2);
        assert_eq!(listed(&mut store(&scratch)), [2], "{point:?}");
    }
}

#[test]
fn a_crash_while_a_store_or_an_index_is_set_aside_deletes_nothing() {
    let scratch = ScratchDirectory::new("hexboard_crash_aside");
    ingest(&mut store(&scratch), 1);
    let before = files_under(&folder(&scratch));
    let other = TestKeys { account: 2, ..KEYS };
    for point in [CrashPoint::AfterStoreSetAside, CrashPoint::BeforeRename(KEY_NAME)] {
        crashed(point, || {
            let _ = store_with(&scratch, other).add_blob(item(2), None, &formats(2), NOW);
        });
    }
    let aside = scratch.path.join("Hexboard").join("store.unreadable-20261220");
    assert_eq!(files_under(&aside), before);
    let mut later = store_with(&scratch, other);
    let id = ingest(&mut later, 3);
    assert_eq!(listed(&mut later), [3]);

    damage(&folder(&scratch).join(INDEX_NAME), 1);
    crashed(CrashPoint::AfterIndexSetAside, || {
        let _ = store_with(&scratch, other).save(NOW, |_| {});
    });
    assert_eq!(listed(&mut later), [3]);
    assert!(folder(&scratch).join("index.hbx.bad").exists() && blob_path(&folder(&scratch), id).exists());
}
