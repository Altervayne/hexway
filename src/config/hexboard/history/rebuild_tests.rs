//! What is kept when the index, an item or a file cannot be trusted to tell
//! the whole list: rebuilt lists and their lost pins, an old index put back,
//! items that do not read now, deletions that fail, and newer items.

use super::blob_codec::{PlainParts, encode as encode_blob};
use super::index_codec;
use super::sealer::KeyKeeper;
use super::stored_item::encode as encode_item;
use super::tagged::{Record, push};
use super::test_store::{
    KEYS, NOW, TestKeys, blob_path, damage, files_under, folder, formats, ingest, item, listed, set_aside, store, store_with,
};
use super::{BlobError, HistoryStore, StoreCondition, StoreError};
use crate::config::scratch::ScratchDirectory;
use std::fs::File;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

const MINUTE: u64 = 60 * 1000;
// Another program's handle that lets the file be read but not deleted.
const SHARE_READ: u32 = 1;

fn held(path: &Path, share: u32) -> File {
    std::fs::OpenOptions::new().read(true).share_mode(share).open(path).unwrap()
}

/// The time `minutes` after the files a test makes are written.
fn after(minutes: u64) -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    now.as_millis() as u64 + minutes * MINUTE
}

fn pin(store: &mut HistoryStore, id: u64) {
    let pin = |contents: &mut super::Contents| {
        contents.entries.iter_mut().filter(|entry| entry.item.id == id).for_each(|entry| entry.item.pinned = true);
    };
    store.save(NOW, pin).unwrap();
}

#[test]
fn a_rebuilt_list_says_so_until_acknowledged_and_is_not_cleared_before() {
    let scratch = ScratchDirectory::new("hexboard_rebuilt_told");
    let mut store = store(&scratch);
    let pinned = ingest(&mut store, 1);
    ingest(&mut store, 2);
    pin(&mut store, pinned);
    damage(&folder(&scratch).join("index.hbx"), 1);

    // Nobody was shown the rebuilt list yet, so nothing is acknowledged.
    assert!(matches!(store.clear_unpinned(NOW), Err(StoreError::NotAcknowledged)));
    assert_eq!(store.acknowledge(NOW).unwrap().condition, StoreCondition::Rebuilt);

    // The next copy, a restart and the change itself all still see it.
    ingest(&mut store, 3);
    let mut later = self::store(&scratch);
    assert_eq!(later.load(NOW).condition, StoreCondition::Rebuilt);
    let mut seen = None;
    let saved = later.save(NOW, |contents| seen = Some(std::mem::replace(&mut contents.condition, StoreCondition::Read)));
    assert_eq!((seen, saved.unwrap().condition), (Some(StoreCondition::Rebuilt), StoreCondition::Rebuilt));
    assert!(matches!(later.clear_unpinned(NOW), Err(StoreError::NotAcknowledged)));
    assert!(blob_path(&folder(&scratch), pinned).exists());

    assert_eq!(later.acknowledge(NOW).unwrap().condition, StoreCondition::Read);
    assert_eq!(self::store(&scratch).load(NOW).condition, StoreCondition::Read);
    pin(&mut later, pinned);
    assert_eq!(later.clear_unpinned(NOW).unwrap().entries.len(), 1);
    assert_eq!(later.read_body(pinned).unwrap(), formats(1));
}

#[test]
fn an_older_index_put_back_lists_the_newer_items_again_and_deletes_none() {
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
    assert_eq!((used(&contents), contents.condition), (vec![2, 1], StoreCondition::Rebuilt));
    assert_eq!(files_under(&folder(&scratch)), before, "loading writes nothing");

    let year = 365 * 24 * 60;
    let saved = later.save(after(year), |_| {}).unwrap();
    assert_eq!((used(&saved), saved.condition), (vec![2, 1], StoreCondition::Rebuilt));
    assert_eq!(later.read_body(newer).unwrap(), formats(2));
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

#[test]
fn a_deletion_that_fails_is_counted_not_listed_and_tried_again() {
    let scratch = ScratchDirectory::new("hexboard_delete_fails");
    let mut store = store(&scratch);
    let id = ingest(&mut store, 1);
    let blob = blob_path(&folder(&scratch), id);
    let handle = held(&blob, SHARE_READ);
    let saved = store.save(NOW, |contents| contents.entries.clear()).unwrap();
    assert_eq!((saved.entries.len(), saved.files_left), (0, 1));
    // Not listed again however long it stays, in this run or the next.
    let mut later = self::store(&scratch);
    let contents = later.load(after(60));
    assert_eq!((contents.entries.len(), contents.files_left, contents.condition), (0, 1, StoreCondition::Read));
    assert_eq!(later.save(after(60), |_| {}).unwrap().files_left, 1);
    drop(handle);
    assert_eq!(later.save(after(60), |_| {}).unwrap().files_left, 0);
    assert!(!blob.exists());
    let quiet = files_under(&folder(&scratch));
    later.save(after(60), |_| {}).unwrap();
    assert_eq!(files_under(&folder(&scratch)), quiet, "its record went with it");
}

#[test]
fn an_item_that_cannot_be_read_now_stays_and_stops_nothing() {
    let scratch = ScratchDirectory::new("hexboard_item_held");
    let mut store = store(&scratch);
    let id = ingest(&mut store, 1);
    ingest(&mut store, 2);
    damage(&folder(&scratch).join("index.hbx"), 1);
    let handle = held(&blob_path(&folder(&scratch), id), 0);
    assert_eq!(store.load(NOW).unread, 1);
    ingest(&mut store, 3);
    assert_eq!(listed(&mut store), [3, 2]);
    drop(handle);
    let contents = store.save(after(15), |_| {}).unwrap();
    assert_eq!((contents.unread, contents.entries.len()), (0, 3), "it is listed once it reads");
    assert_eq!(store.read_body(id).unwrap(), formats(1));
}

#[test]
fn everything_is_cleared_whatever_the_store_says_and_its_files_that_stay_are_not_listed() {
    // A newer index, a newer key, and a key that cannot be asked for.
    for (name, unavailable) in [("index.hbx", None), ("key.hbk", None), ("none", Some(0x8007_06BA))] {
        let scratch = ScratchDirectory::new("hexboard_clear_all_states");
        ingest(&mut store(&scratch), 1);
        if let Ok(mut bytes) = std::fs::read(folder(&scratch).join(name)) {
            bytes[4] = 2;
            std::fs::write(folder(&scratch).join(name), bytes).unwrap();
        }
        let mut later = store_with(&scratch, TestKeys { unavailable, ..KEYS });
        assert_eq!(later.clear_everything().unwrap().condition, StoreCondition::Read, "{name}");
        ingest(&mut later, 2);
        assert_eq!(listed(&mut store(&scratch)), [2], "{name}");
    }

    let scratch = ScratchDirectory::new("hexboard_clear_all_held");
    let mut store = store(&scratch);
    let id = ingest(&mut store, 1);
    ingest(&mut store, 2);
    damage(&folder(&scratch).join("index.hbx"), 1);
    let handle = held(&blob_path(&folder(&scratch), id), 0);
    let cleared = store.clear_everything().unwrap();
    assert_eq!((cleared.entries.len(), cleared.files_left), (0, 1));
    assert_eq!(store.load(after(60)).condition, StoreCondition::Read);
    drop(handle);
    assert_eq!(store.save(NOW, |_| {}).unwrap().files_left, 0);
    assert!(!blob_path(&folder(&scratch), id).exists());
}

#[test]
fn a_file_of_a_newer_build_is_neither_listed_renamed_nor_deleted() {
    let scratch = ScratchDirectory::new("hexboard_items_newer");
    let mut store = store(&scratch);
    let known = ingest(&mut store, 1);
    let key = std::fs::read(folder(&scratch).join("key.hbk")).unwrap();
    let sealer = KEYS.unwrap(&key[6..]).ok().unwrap();
    // One whose header opens and holds a kind this build does not know, and
    // one of a newer version.
    let (strange, versioned) = (0x77, 0x78);
    let mut header = encode_item(&crate::hexboard::Item { id: strange, ..item(7) }, &[]).unwrap();
    push(&mut header, 2, &[200]).unwrap();
    // A content of a shape this build does not read.
    let parts = PlainParts { header: &header, thumbnail: None, content: b"new" };
    std::fs::write(blob_path(&folder(&scratch), strange), encode_blob(strange, &parts, &*sealer).unwrap()).unwrap();
    let mut bytes = std::fs::read(blob_path(&folder(&scratch), known)).unwrap();
    bytes[4] = 2;
    std::fs::write(blob_path(&folder(&scratch), versioned), bytes).unwrap();
    assert!(matches!(store.read_body(strange), Err(BlobError::Newer)));

    let whole = || {
        [strange, versioned].iter().all(|&id| {
            let blob = blob_path(&folder(&scratch), id);
            blob.exists() && !set_aside(&blob).exists()
        })
    };
    assert_eq!(store.save(after(60), |_| {}).unwrap().entries.len(), 1);
    assert!(whole());
    store.clear_unpinned(after(60)).unwrap();
    assert!(whole(), "clearing keeps what may be pinned");
    damage(&folder(&scratch).join("index.hbx"), 1);
    assert_eq!(store.save(after(60), |_| {}).unwrap().entries.len(), 0);
    assert!(whole());
}

#[test]
fn a_damaged_file_beside_a_record_not_read_is_neither_renamed_nor_cleared() {
    let scratch = ScratchDirectory::new("hexboard_record_unknown");
    let mut store = store(&scratch);
    ingest(&mut store, 1);
    let key = std::fs::read(folder(&scratch).join("key.hbk")).unwrap();
    let sealer = KEYS.unwrap(&key[6..]).ok().unwrap();
    let mut contents = store.load(NOW);
    contents.others.push(Record { tag: 77, value: vec![1] });
    let index = index_codec::encode(&contents, &*sealer).unwrap();
    std::fs::write(folder(&scratch).join("index.hbx"), index).unwrap();
    // The record may say that these two are listed, pinned and still whole.
    let (file, aside) = (blob_path(&folder(&scratch), 0x98), set_aside(&blob_path(&folder(&scratch), 0x99)));
    std::fs::write(&file, b"HXBI").unwrap();
    std::fs::write(&aside, b"HXBI").unwrap();
    store.save(after(60), |_| {}).unwrap();
    store.clear_unpinned(after(60)).unwrap();
    assert!(file.exists() && aside.exists());
}

#[test]
fn an_unlisted_item_whose_header_does_not_open_is_renamed_once_it_is_not_new() {
    let scratch = ScratchDirectory::new("hexboard_unlisted_damaged");
    let mut store = store(&scratch);
    ingest(&mut store, 1);
    let blob = blob_path(&folder(&scratch), 0x99);
    std::fs::write(&blob, b"HXBI").unwrap();
    store.save(after(5), |_| {}).unwrap();
    assert!(blob.exists());
    store.save(after(15), |_| {}).unwrap();
    assert_eq!(std::fs::read(set_aside(&blob)).unwrap(), b"HXBI");
}
