//! Key loss against damage: a lost key moves the whole store aside, damage
//! stays with its item or its index, a system that does not answer changes
//! nothing, and none of them deletes a file.

use super::test_store::{
    KEYS, NOW, SECRET, TestKeys, blob_path, damage, files_under, folder, formats, ingest, item, listed, set_aside, store,
    store_with,
};
use super::{BlobError, HistoryStore, KeyKeeper, KeyRefused, MadeKey, Sealer, StoreCondition, StoreError};
use crate::config::held_images::rename_for_tests;
use crate::config::scratch::ScratchDirectory;
use std::sync::Mutex;

/// The names in the folder that holds the store.
fn beside(scratch: &ScratchDirectory) -> Vec<String> {
    let listed = std::fs::read_dir(scratch.path.join("Hexboard")).unwrap();
    let mut names: Vec<String> = listed.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

#[test]
fn a_lost_key_reads_as_empty_and_the_next_write_moves_the_store_aside() {
    let scratch = ScratchDirectory::new("hexboard_key_lost");
    let id = ingest(&mut store(&scratch), 1);
    let before = files_under(&folder(&scratch));

    let other = TestKeys { account: 2, ..KEYS };
    let mut later = store_with(&scratch, other);
    assert_eq!(later.load(NOW).condition, StoreCondition::KeyLost);
    assert!(matches!(later.read_body(id), Err(BlobError::NoKey)));
    assert_eq!(files_under(&folder(&scratch)), before, "reading moves nothing");

    ingest(&mut later, 2);
    assert_eq!(listed(&mut later), [2]);
    assert_eq!(beside(&scratch), ["store", "store.lock", "store.unreadable-20261220"]);
    let aside = scratch.path.join("Hexboard").join("store.unreadable-20261220");
    assert_eq!(files_under(&aside), before, "the old store is whole");

    // The first account again, the same day: another name, and nothing lost.
    ingest(&mut store(&scratch), 3);
    assert_eq!(beside(&scratch).len(), 4);
    assert_eq!(files_under(&aside), before);
    // Named back, the old store opens for its account.
    std::fs::remove_dir_all(folder(&scratch)).unwrap();
    std::fs::rename(&aside, folder(&scratch)).unwrap();
    assert_eq!(listed(&mut store(&scratch)), [1]);
}

#[test]
fn a_store_whose_key_file_is_gone_or_broken_is_moved_aside_whole() {
    for broken in [None, Some(&b""[..]), Some(b"HXBK\x01\x00"), Some(b"garbage")] {
        let scratch = ScratchDirectory::new("hexboard_key_file_gone");
        ingest(&mut store(&scratch), 1);
        let key = folder(&scratch).join("key.hbk");
        match broken {
            None => std::fs::remove_file(&key).unwrap(),
            Some(bytes) => std::fs::write(&key, bytes).unwrap(),
        }
        let before = files_under(&folder(&scratch));
        let mut later = store(&scratch);
        assert_eq!(later.load(NOW).condition, StoreCondition::KeyLost, "{broken:?}");
        ingest(&mut later, 2);
        let aside = scratch.path.join("Hexboard").join("store.unreadable-20261220");
        assert_eq!(files_under(&aside), before);
    }
}

#[test]
fn a_key_that_cannot_be_asked_for_now_changes_nothing() {
    let scratch = ScratchDirectory::new("hexboard_key_unavailable");
    ingest(&mut store(&scratch), 1);
    let before = files_under(&folder(&scratch));
    let mut later = store_with(&scratch, TestKeys { unavailable: Some(0x8007_06BA), ..KEYS });
    assert_eq!(later.load(NOW).condition, StoreCondition::Unavailable);
    assert!(matches!(later.add_blob(item(2), None, &[], NOW), Err(StoreError::KeyUnavailable(0x8007_06BA))));
    assert!(matches!(later.save(NOW, |contents| contents.entries.clear()), Err(StoreError::KeyUnavailable(_))));
    assert_eq!(files_under(&folder(&scratch)), before);
    assert_eq!(beside(&scratch), ["store", "store.lock"]);
}

#[test]
fn a_damaged_item_is_marked_and_its_file_renamed_and_nothing_else_moves() {
    let scratch = ScratchDirectory::new("hexboard_item_damaged");
    let mut store = store(&scratch);
    let (bad, good) = (ingest(&mut store, 1), ingest(&mut store, 2));
    damage(&blob_path(&folder(&scratch), bad), 1);
    let bytes = std::fs::read(blob_path(&folder(&scratch), bad)).unwrap();
    assert!(matches!(store.read_body(bad), Err(BlobError::Damaged)));
    assert!(blob_path(&folder(&scratch), bad).exists(), "a read renames nothing");

    let contents = store.save(NOW, |_| {}).unwrap();
    assert_eq!(contents.entries.iter().map(|entry| entry.damaged).collect::<Vec<_>>(), [false, true]);
    let aside = set_aside(&blob_path(&folder(&scratch), bad));
    assert_eq!(std::fs::read(&aside).unwrap(), bytes, "kept as it was");
    assert_eq!(beside(&scratch), ["store", "store.lock"], "damage is not a lost key");
    assert_eq!(store.read_body(good).unwrap(), formats(2));
    // It stays listed until it is taken out.
    assert!(self::store(&scratch).load(NOW).entries[1].damaged);
    store.save(NOW, |contents| contents.entries.retain(|entry| !entry.damaged)).unwrap();
    assert!(!aside.exists());
    assert_eq!(listed(&mut store), [2]);
}

#[test]
fn a_damaged_item_goes_a_week_after_a_trusted_clock_first_saw_it_whatever_its_file_says() {
    let scratch = ScratchDirectory::new("hexboard_damage_ages");
    let mut store = store(&scratch);
    let bad = ingest(&mut store, 1);
    ingest(&mut store, 2);
    let blob = blob_path(&folder(&scratch), bad);
    damage(&blob, 1);
    // An old file, which may not even let its date be set.
    let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1);
    std::fs::File::options().write(true).open(&blob).unwrap().set_modified(old).unwrap();
    assert!(store.read_body(bad).is_err());
    let day = 24 * 60 * 60 * 1000;
    let mut left = |now: u64, trusted: bool| {
        store.save(now, |contents| contents.drop_damage = trusted).unwrap().entries.len()
    };
    assert_eq!(left(NOW, true), 2, "set aside");
    assert_eq!(left(NOW + 900 * day, false), 2, "a clock not trusted counts for nothing");
    assert_eq!(left(NOW + day, true), 2, "the wait begins");
    assert_eq!(left(NOW + 8 * day, true), 2);
    assert_eq!(left(NOW + 900 * day, false), 2);
    assert_eq!(left(NOW + 8 * day + 1, true), 1);
    assert!(!set_aside(&blob).exists());
}

#[test]
fn an_index_set_aside_goes_after_a_week_and_nothing_damaged_does_while_the_list_is_rebuilt() {
    let scratch = ScratchDirectory::new("hexboard_index_ages");
    let mut store = store(&scratch);
    ingest(&mut store, 1);
    damage(&folder(&scratch).join("index.hbx"), 1);
    // Its file is dated by the disk, so this starts there too.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    let day = 24 * 60 * 60 * 1000;
    let aside = folder(&scratch).join("index.hbx.bad");
    store.save(now, |contents| contents.drop_damage = true).unwrap();
    store.save(now + 8 * day, |contents| contents.drop_damage = true).unwrap();
    assert!(aside.exists(), "nobody was told yet");
    store.acknowledge(now).unwrap();
    store.save(now + 6 * day, |contents| contents.drop_damage = true).unwrap();
    assert!(aside.exists());
    store.save(now + 8 * day, |contents| contents.drop_damage = true).unwrap();
    assert!(!aside.exists());
}

#[test]
fn a_damaged_thumbnail_does_not_damage_its_item() {
    let scratch = ScratchDirectory::new("hexboard_thumbnail_damaged");
    let mut store = store(&scratch);
    let id = ingest(&mut store, 1);
    let content = formats(1).iter().map(|_| format!("{SECRET} body 1").len()).sum::<usize>() + 6 + 16;
    damage(&blob_path(&folder(&scratch), id), content + 1);
    assert!(matches!(store.read_thumbnail(id), Err(BlobError::Damaged)));
    assert_eq!(store.read_body(id).unwrap(), formats(1));
    assert!(!store.save(NOW, |_| {}).unwrap().entries[0].damaged);
}

#[test]
fn a_damaged_or_missing_index_is_rebuilt_from_the_items() {
    for damaged in [true, false] {
        let scratch = ScratchDirectory::new("hexboard_index_rebuilt");
        let mut store = store(&scratch);
        let bad = ingest(&mut store, 1);
        ingest(&mut store, 3);
        ingest(&mut store, 2);
        let index = folder(&scratch).join("index.hbx");
        if damaged {
            damage(&index, 1);
        } else {
            std::fs::remove_file(&index).unwrap();
        }
        // This item's own header does not open either.
        let blob = blob_path(&folder(&scratch), bad);
        let mut bytes = std::fs::read(&blob).unwrap();
        bytes[22] ^= 1;
        std::fs::write(&blob, bytes).unwrap();

        let contents = store.load(NOW);
        assert_eq!((contents.condition, contents.classifier), (StoreCondition::Rebuilt, 0));
        assert_eq!(listed(&mut store), [3, 2], "last used first");
        assert_eq!(store.save(NOW, |_| {}).unwrap().condition, StoreCondition::Rebuilt);
        assert_eq!(listed(&mut self::store(&scratch)), [3, 2]);
        assert!(set_aside(&blob).exists() && !blob.exists());
        assert_eq!(folder(&scratch).join("index.hbx.bad").exists(), damaged);
    }
}

#[test]
fn an_item_whole_again_at_the_save_keeps_its_file() {
    let scratch = ScratchDirectory::new("hexboard_damage_passed");
    let mut store = store(&scratch);
    let id = ingest(&mut store, 1);
    let blob = blob_path(&folder(&scratch), id);
    let whole = std::fs::read(&blob).unwrap();
    damage(&blob, 1);
    assert!(matches!(store.read_body(id), Err(BlobError::Damaged)));
    std::fs::write(&blob, whole).unwrap();
    assert!(!store.save(NOW, |_| {}).unwrap().entries[0].damaged);
    assert!(blob.exists() && !set_aside(&blob).exists());
}

#[test]
fn a_key_file_lost_while_its_key_is_held_is_written_back() {
    for broken in [None, Some(&b""[..]), Some(b"HXBK\x01\x00"), Some(b"garbage")] {
        let scratch = ScratchDirectory::new("hexboard_key_written_back");
        let mut running = store(&scratch);
        let id = ingest(&mut running, 1);
        let key = folder(&scratch).join("key.hbk");
        let bytes = std::fs::read(&key).unwrap();
        match broken {
            None => std::fs::remove_file(&key).unwrap(),
            Some(bytes) => std::fs::write(&key, bytes).unwrap(),
        }
        let before = files_under(&folder(&scratch));
        assert_eq!(running.load(NOW).condition, StoreCondition::Read);
        assert_eq!(running.read_body(id).unwrap(), formats(1));
        assert_eq!(files_under(&folder(&scratch)), before, "reading writes nothing");

        ingest(&mut running, 2);
        assert_eq!(beside(&scratch), ["store", "store.lock"]);
        assert_eq!(std::fs::read(&key).unwrap(), bytes);
        assert_eq!(listed(&mut store(&scratch)), [2, 1]);
        // What the file held is kept.
        let kept = std::fs::read(folder(&scratch).join("key.hbk.bad")).ok();
        assert_eq!(kept.as_deref(), broken);
    }
}

/// Keys that change the store's files once, between the read of its key and
/// the read of anything the key opens.
struct Racing(Mutex<Option<Box<dyn FnOnce() + Send>>>);

impl KeyKeeper for Racing {
    fn make(&self) -> Result<MadeKey, u32> {
        KEYS.make()
    }

    fn unwrap(&self, wrapped: &[u8]) -> Result<Box<dyn Sealer>, KeyRefused> {
        if let Some(race) = self.0.lock().unwrap().take() {
            race();
        }
        KEYS.unwrap(wrapped)
    }
}

#[test]
fn a_key_started_during_a_read_is_not_taken_for_damage() {
    let scratch = ScratchDirectory::new("hexboard_key_race");
    let after = ScratchDirectory::new("hexboard_key_race_after");
    let id = ingest(&mut store(&after), 2);
    let racing = || {
        let _ = std::fs::remove_dir_all(folder(&scratch));
        ingest(&mut store(&scratch), 1);
        let (from, to) = (folder(&after), folder(&scratch));
        let race = move || {
            for (name, bytes) in files_under(&from) {
                std::fs::write(to.join(name), bytes).unwrap();
            }
        };
        HistoryStore::new(folder(&scratch), Box::new(Racing(Mutex::new(Some(Box::new(race))))), rename_for_tests)
    };
    assert_eq!(racing().load(NOW).condition, StoreCondition::Read);
    assert_eq!(racing().read_body(id).unwrap(), formats(2));
}

#[test]
fn another_key_put_in_place_of_the_held_one_is_set_aside() {
    let scratch = ScratchDirectory::new("hexboard_key_swapped");
    let other = ScratchDirectory::new("hexboard_key_swapped_other");
    let mut running = store(&scratch);
    ingest(&mut running, 1);
    ingest(&mut store(&other), 9);
    let foreign = std::fs::read(folder(&other).join("key.hbk")).unwrap();
    std::fs::write(folder(&scratch).join("key.hbk"), &foreign).unwrap();
    ingest(&mut running, 2);
    assert_eq!(listed(&mut store(&scratch)), [2, 1]);
    assert_eq!(std::fs::read(folder(&scratch).join("key.hbk.bad")).unwrap(), foreign);
}

#[test]
fn a_held_key_that_opens_nothing_any_more_is_not_written_back() {
    let scratch = ScratchDirectory::new("hexboard_key_held_stale");
    let mut stale = store(&scratch);
    ingest(&mut stale, 1);
    // Another process starts a new key, whose file is then lost.
    let mut other = store(&scratch);
    other.clear_everything().unwrap();
    ingest(&mut other, 2);
    let before = files_under(&folder(&scratch));
    std::fs::remove_file(folder(&scratch).join("key.hbk")).unwrap();
    assert_eq!(stale.load(NOW).condition, StoreCondition::KeyLost);
    assert_eq!(listed(&mut other), [2]);
    other.save(NOW, |_| {}).unwrap();
    assert_eq!(files_under(&folder(&scratch)), before, "the one that holds it writes it back");
    assert_eq!(listed(&mut stale), [2]);
}
