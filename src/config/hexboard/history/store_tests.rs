//! The store on disk: what it lists again, what each act deletes, that nothing
//! is written in plain, and two writers at once.

use super::test_store::{
    KEYS, NOW, SECRET, TestKeys, files_under, files_with_the_secret, folder, formats, ingest, item, listed,
    store, store_with,
};
use super::{BlobError, HistoryStore, StoreCondition, StoreError, StoredFile, StoredFormat};
use crate::config::scratch::ScratchDirectory;
use crate::config::write_lock::WriteLock;
use std::path::Path;

const DAY_MS: u64 = 24 * 60 * 60 * 1000;

fn names(folder: &Path) -> Vec<String> {
    files_under(folder).into_iter().map(|(name, _)| name).collect()
}

/// The time now, past the write times of the files a test makes.
fn clock() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64
}

#[test]
fn a_store_lists_and_opens_again_what_it_was_given() {
    let scratch = ScratchDirectory::new("hexboard_store_round_trip");
    let mut first = store(&scratch);
    assert_eq!(first.load(NOW).condition, StoreCondition::Empty);
    assert!(!scratch.path.join("Hexboard").exists(), "loading creates nothing");
    let (older, newer) = (ingest(&mut first, 1), ingest(&mut first, 2));

    let mut later = store(&scratch);
    let before = files_under(&folder(&scratch));
    let contents = later.load(NOW);
    assert_eq!(contents.condition, StoreCondition::Read);
    assert_eq!(contents.entries.iter().map(|entry| entry.item.id).collect::<Vec<_>>(), [newer, older]);
    assert_eq!(later.read_body(older).unwrap(), formats(1));
    assert_eq!(later.read_thumbnail(older).unwrap().unwrap(), format!("{SECRET} thumbnail").into_bytes());
    assert!(matches!(later.read_body(older ^ 1), Err(BlobError::Missing)));
    assert_eq!(files_under(&folder(&scratch)), before, "reading writes nothing");
    later.save(NOW, |_| {}).unwrap();
    assert_eq!(files_under(&folder(&scratch)), before, "nothing changed, nothing written");
}

#[test]
fn no_file_ever_holds_or_names_what_was_copied() {
    let private = |hides: bool, name: &str| {
        let scratch = ScratchDirectory::new(name);
        let mut store = store_with(&scratch, TestKeys { hides, ..KEYS });
        ingest(&mut store, 1);
        let path: Vec<u16> = format!(r"C:\{SECRET}\a.txt").encode_utf16().collect();
        let all = [
            StoredFormat::Html { document: SECRET.to_owned(), fragment: 0..5 },
            StoredFormat::Rtf(SECRET.into()),
            StoredFormat::Files(vec![StoredFile { path, directory: false, bytes: 1 }]),
        ];
        store.add_blob(item(2), None, &all, NOW).unwrap();
        files_with_the_secret(&scratch.path)
    };
    assert_eq!(private(true, "hexboard_no_plaintext"), Vec::<String>::new());
    // The search does find it when a sealer hides nothing.
    assert_eq!(private(false, "hexboard_plaintext_control").len(), 3);
}

#[test]
fn a_newer_store_is_read_and_never_written_or_swept() {
    let scratch = ScratchDirectory::new("hexboard_store_newer");
    let mut store = store(&scratch);
    ingest(&mut store, 1);
    let index = folder(&scratch).join("index.hbx");
    let mut bytes = std::fs::read(&index).unwrap();
    bytes[4] = 2;
    std::fs::write(&index, bytes).unwrap();
    let before = files_under(&folder(&scratch));
    assert_eq!(store.load(NOW).condition, StoreCondition::Newer);
    let late = clock() + 9 * DAY_MS;
    assert!(matches!(store.add_blob(item(2), None, &[], late), Err(StoreError::Newer)));
    assert!(matches!(store.save(late, |contents| contents.entries.clear()), Err(StoreError::Newer)));
    assert!(matches!(store.clear_unpinned(late), Err(StoreError::Newer)));
    assert_eq!(files_under(&folder(&scratch)), before);
}

#[test]
fn clearing_keeps_pins_and_clearing_everything_starts_a_new_key() {
    let scratch = ScratchDirectory::new("hexboard_clear");
    let mut store = store(&scratch);
    let pinned = ingest(&mut store, 1);
    ingest(&mut store, 2);
    store.save(NOW, |contents| contents.entries[1].item.pinned = true).unwrap();
    std::fs::write(folder(&scratch).join("index.hbx.bad"), b"old").unwrap();
    let cleared = store.clear_unpinned(NOW).unwrap();
    assert_eq!((cleared.entries.len(), cleared.files_left), (1, 0));
    let blob = format!("items/{pinned:016x}.hbi");
    assert_eq!(names(&folder(&scratch)), ["index.hbx", &blob, "key.hbk"]);
    assert_eq!(store.read_body(pinned).unwrap(), formats(1));

    let key = std::fs::read(folder(&scratch).join("key.hbk")).unwrap();
    assert!(store.clear_everything().unwrap().entries.is_empty());
    assert_eq!(names(&folder(&scratch)), ["index.hbx", "key.hbk"]);
    assert_ne!(std::fs::read(folder(&scratch).join("key.hbk")).unwrap(), key);
    ingest(&mut store, 3);
    assert_eq!(listed(&mut self::store(&scratch)), [3]);
}

#[test]
fn a_store_follows_the_key_another_process_starts() {
    let scratch = ScratchDirectory::new("hexboard_key_followed");
    let (mut one, mut two) = (store(&scratch), store(&scratch));
    ingest(&mut one, 1);
    assert_eq!(listed(&mut two), [1]);
    one.clear_everything().unwrap();
    let id = ingest(&mut one, 2);
    assert_eq!(two.read_body(id).unwrap(), formats(2));
    ingest(&mut two, 3);
    assert_eq!(listed(&mut one), [3, 2]);
}

#[test]
fn two_writers_lose_neither_item_and_a_held_lock_refuses() {
    let scratch = ScratchDirectory::new("hexboard_two_writers");
    let until_free = |run: &mut dyn FnMut() -> Result<(), StoreError>| loop {
        match run() {
            Err(StoreError::Locked(refused)) if refused.is_held() => std::thread::yield_now(),
            done => break done.expect("written"),
        }
    };
    let write = |mut store: HistoryStore, start: u64| {
        for used in start..start + 10 {
            let mut added = None;
            until_free(&mut || store.add_blob(item(used), None, &formats(used), NOW).map(|item| added = Some(item)));
            let added = added.unwrap();
            until_free(&mut || store.save(NOW, |contents| contents.push_front(added.clone())).map(|_| ()));
        }
    };
    std::thread::scope(|scope| {
        for start in [100, 200] {
            let store = store(&scratch);
            scope.spawn(move || write(store, start));
        }
    });
    let mut kept = listed(&mut store(&scratch));
    kept.sort_unstable();
    assert_eq!(kept, (100..110).chain(200..210).collect::<Vec<_>>());

    let held = WriteLock::take(&folder(&scratch)).unwrap();
    assert!(matches!(store(&scratch).save(NOW, |_| {}), Err(StoreError::Locked(refused)) if refused.is_held()));
    drop(held);
}
