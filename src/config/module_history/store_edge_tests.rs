//! The store's edges on scratch folders: key changes for entries that are
//! not there, a `[history]` or an entry with a bad line, a repeated entry,
//! entries the same save adds kept from the caps, a time outside the years
//! a file can hold, a path that is not Unicode, a failed save after a
//! broken file was set aside, and a held lock.

use super::caps::{CapCuts, payloads_dropped};
use super::entry::{EntryBody, FileReference, HistoryEntry, Payload, TextRead};
use super::entry_fields::{EARLIEST_WRITTEN, EntryUpdate, LATEST_WRITTEN};
use crate::config::state_file::format_instant;
use super::store_read::{StoreCondition, read_store};
use super::store_save::{StoreNotSaved, save_store};
use super::store_tests::{AT, adds, entry, id, saved, shot};
use super::{HistoryModule, store_path};
use crate::config::scratch::ScratchDirectory;
use crate::config::settings::StoreOperation;
use crate::config::write_lock::{LockRefused, WriteLock};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

const MB: u64 = 1024 * 1024;

fn text(counter: u16, created: i64) -> HistoryEntry {
    entry(counter, created, EntryBody::Text(TextRead { characters: 1, lines: 1, text_kept: false, too_long: false }))
}

#[test]
fn a_key_change_for_an_entry_that_is_not_there_is_skipped_never_a_stub() {
    let scratch = ScratchDirectory::new("module_history_no_stub");
    saved(&scratch.path, |_| adds(&[entry(1, AT, shot(Some(Payload::Kept { bytes: 9 }), None))]));
    std::fs::write(
        store_path(&scratch.path),
        [std::fs::read_to_string(store_path(&scratch.path)).unwrap(), format!("\r\n[{}]\r\nkind = text\r\noops\r\n", id(5).section())].concat(),
    )
    .unwrap();
    let added = entry(2, AT, shot(Some(Payload::Kept { bytes: 9 }), None));
    let written = saved(&scratch.path, |_| {
        let mut operations = EntryUpdate::payload_dropped(&id(99)).operations();
        operations.push(StoreOperation::RemoveRecord { section: id(1).section() });
        operations.extend(EntryUpdate::payload_dropped(&id(1)).operations());
        operations.extend(EntryUpdate::payload_dropped(&id(5)).operations());
        operations.extend(adds(std::slice::from_ref(&added)));
        operations.extend(EntryUpdate::payload_dropped(&id(2)).operations());
        operations
    });
    let file = std::fs::read_to_string(store_path(&scratch.path)).unwrap();
    assert!(!file.contains(id(99).as_str()) && !file.contains(id(1).as_str()), "{file}");
    assert!(file.contains("oops\r\n"), "the entry with a bad line is left as it is: {file}");
    let ids: Vec<_> = written.entries.iter().map(|entry| entry.id.clone()).collect();
    assert_eq!(ids, [id(2)]);
    assert_eq!(written.entries[0].kept_payload_bytes(), None, "an update after its add in the same save applies");
}

#[test]
fn a_history_section_with_a_bad_line_counts_as_newer_and_is_never_saved() {
    let scratch = ScratchDirectory::new("module_history_history_faulted");
    let file = "[history]\r\nschema = 2\r\nnot a key\r\n[entry.20261109-145204-00001a2c-0001]\r\nkind = text\r\n\
                created = 2026-11-09T14:52:04Z\r\ncharacters = 5\r\nlines = 1\r\n";
    std::fs::write(store_path(&scratch.path), file).unwrap();
    assert!(read_store(&scratch.path).unwrap().is_newer());
    let refused = save_store(HistoryModule::Hexsnap, &scratch.path, AT, |_| adds(&[text(2, AT)]));
    assert!(matches!(refused, Err(StoreNotSaved::Newer(_))), "{refused:?}");
    assert_eq!(std::fs::read_to_string(store_path(&scratch.path)).unwrap(), file);
}

#[test]
fn an_entry_with_a_bad_line_or_repeated_is_listed_and_can_be_removed() {
    let scratch = ScratchDirectory::new("module_history_faulted_entries");
    let body = |counter: u16| format!("[{}]\r\nkind = text\r\ncreated = 2026-11-09T14:52:04Z\r\ncharacters = 5\r\nlines = 1\r\n", id(counter).section());
    let file = [
        "[history]\r\nschema = 1\r\n".to_owned(),
        body(1),
        body(1).replace("lines = 1", "lines = 2"),
        body(2).replace("lines = 1", "no equals sign"),
        body(3).replace("lines = 1", "no equals sign"),
        body(3),
    ]
    .concat();
    std::fs::write(store_path(&scratch.path), file).unwrap();
    let read = read_store(&scratch.path).unwrap();
    assert_eq!(read.entries.iter().map(|entry| entry.id.clone()).collect::<Vec<_>>(), [id(1)]);
    let others: Vec<_> = read.others.iter().map(|other| (other.id.clone(), other.created)).collect();
    assert_eq!(others, [(id(2), None), (id(3), None)], "each listed once");
    assert_eq!(read.every_entry().len(), 3, "the caps count all three");
    let removed = saved(&scratch.path, |read| {
        read.every_entry().into_iter().map(|(id, _)| StoreOperation::RemoveRecord { section: id.section() }).collect()
    });
    assert_eq!((removed.entries.len(), removed.others.len()), (0, 0));
    let left = std::fs::read_to_string(store_path(&scratch.path)).unwrap();
    assert!(!left.contains("[entry."), "every copy went: {left}");
}

#[test]
fn a_save_never_removes_or_drops_the_image_of_an_entry_it_adds() {
    let scratch = ScratchDirectory::new("module_history_adds_kept");
    // Written while the clock was a day ahead.
    let ahead: Vec<_> = (0..200).map(|counter| text(counter, AT + 86_400 + i64::from(counter))).collect();
    saved(&scratch.path, |_| adds(&ahead));
    let fresh = [text(300, AT)];
    let capped = save_store(HistoryModule::Hexspan, &scratch.path, AT, |read| {
        let cuts = CapCuts::of(read, &fresh, HistoryModule::Hexspan);
        assert_eq!(cuts.evicted, [id(0)], "the oldest stored entry goes, not the fresh one");
        [adds(&fresh), cuts.operations()].concat()
    })
    .unwrap();
    assert_eq!(capped.entries.len(), 200);
    assert!(capped.entry(&id(300)).is_some());

    let images = ScratchDirectory::new("module_history_adds_kept_images");
    let stored: Vec<_> = (0..50).map(|counter| entry(counter, AT + 86_400 + i64::from(counter), shot(Some(Payload::Kept { bytes: MB }), None))).collect();
    saved(&images.path, |_| adds(&stored));
    let fresh = [entry(300, AT, shot(Some(Payload::Kept { bytes: MB }), None))];
    let read = read_store(&images.path).unwrap();
    assert_eq!(CapCuts::of(&read, &fresh, HistoryModule::Hexsnap).payloads_dropped, [id(0)]);
}

#[test]
fn the_newest_image_alone_over_500_mb_is_dropped_and_older_ones_that_fit_are_kept() {
    let payloads = vec![(id(0), 0, 10 * MB), (id(1), 1, 300 * MB), (id(2), 2, 600 * MB)];
    assert_eq!(payloads_dropped(payloads), [id(2)]);
}

#[test]
fn a_time_outside_the_years_a_file_holds_is_written_as_the_nearer_end() {
    let scratch = ScratchDirectory::new("module_history_created_clamped");
    let read = saved(&scratch.path, |_| adds(&[text(1, i64::MAX), text(2, i64::MIN)]));
    let created: Vec<_> = read.entries.iter().map(|entry| entry.created).collect();
    assert_eq!(created, [LATEST_WRITTEN, EARLIEST_WRITTEN]);
    let file = std::fs::read_to_string(store_path(&scratch.path)).unwrap();
    assert!(file.contains("created = 2200-12-31T23:59:59Z\r\n") && file.contains("created = 1900-01-01T00:00:00Z\r\n"), "{file}");
    // The ends are the calendar's own.
    assert!(format_instant(LATEST_WRITTEN + 1).is_none() && format_instant(EARLIEST_WRITTEN - 1).is_none());
}

#[test]
fn a_path_that_is_not_unicode_is_stored_without_its_file_and_a_bad_file_id_reads_absent() {
    let scratch = ScratchDirectory::new("module_history_not_unicode");
    let path = PathBuf::from(OsString::from_wide(&[u16::from(b'C'), u16::from(b':'), u16::from(b'\\'), 0xD800, u16::from(b'.')]));
    let file = FileReference { path, size: 1, written: 2, file_id: None, volume: None };
    let read = saved(&scratch.path, |_| adds(&[entry(1, AT, shot(None, Some(file)))]));
    let EntryBody::Screenshot(screenshot) = &read.entries[0].body else { panic!("a screenshot") };
    assert_eq!(screenshot.file, None);
    assert!(!std::fs::read_to_string(store_path(&scratch.path)).unwrap().contains("file ="));

    let file_id = |value: &str| {
        let update = EntryUpdate {
            id: id(1),
            keys: [("file", r"C:\a.png"), ("size", "1"), ("written", "2"), ("file_id", value)].map(|(key, value)| (key.to_owned(), value.to_owned())).to_vec(),
        };
        match read.entries[0].updated(&update).map(|entry| entry.body) {
            Some(EntryBody::Screenshot(screenshot)) => screenshot.file.and_then(|file| file.file_id),
            other => panic!("{other:?}"),
        }
    };
    assert!(file_id("000000001a2b3c4d-abababababababababababababababab").is_some());
    assert_eq!(file_id("+00000001a2b3c4d-abababababababababababababababab"), None);
    assert_eq!(file_id("000000001a2b3c4d-+bababababababababababababababab"), None);

    let volume = |value: &str| {
        let keys = [("file", r"E:\DCIM\a.png"), ("size", "1"), ("written", "2"), ("volume", value)];
        let update = EntryUpdate { id: id(1), keys: keys.map(|(key, value)| (key.to_owned(), value.to_owned())).to_vec() };
        match read.entries[0].updated(&update).map(|entry| entry.body) {
            Some(EntryBody::Screenshot(screenshot)) => screenshot.file.and_then(|file| file.volume),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(volume("0E5D0C4A"), Some(0x0E5D_0C4A), "any case");
    for unread in ["+e5d0c4a", "e5d0c4a", "00e5d0c4a", "serial!!"] {
        assert_eq!(volume(unread), None, "{unread}: unknown, and the file still reads");
    }
}

#[test]
fn a_failed_save_after_a_set_aside_leaves_no_store_and_the_next_save_starts_afresh() {
    let scratch = ScratchDirectory::new("module_history_set_aside_then_failed");
    let torn: &[u8] = b"[history]\r\nschema = 1\r\nkind = te\xE2\x82";
    std::fs::write(store_path(&scratch.path), torn).unwrap();
    let bad_value = StoreOperation::SetKey { section: "notes".to_owned(), key: "mine".to_owned(), value: " padded".to_owned() };
    let failed = save_store(HistoryModule::Hexsnap, &scratch.path, AT, |_| vec![bad_value]);
    assert!(matches!(failed, Err(StoreNotSaved::Failed(_))), "{failed:?}");
    // What the person is left with: no history.ini, the broken one aside, whole.
    assert!(!store_path(&scratch.path).exists());
    assert_eq!(std::fs::read(scratch.path.join("history.ini.broken-20261109-145204")).unwrap(), torn);
    assert_eq!(read_store(&scratch.path).unwrap().condition, StoreCondition::Absent);
    let fresh = saved(&scratch.path, |_| adds(&[text(1, AT)]));
    assert_eq!((fresh.condition, fresh.entries.len()), (StoreCondition::Read, 1));
}

#[test]
fn a_held_lock_refuses_the_save_and_leaves_the_file_alone() {
    let scratch = ScratchDirectory::new("module_history_locked");
    saved(&scratch.path, |_| adds(&[text(1, AT)]));
    let before = std::fs::read(store_path(&scratch.path)).unwrap();
    let lock = WriteLock::take(&store_path(&scratch.path)).expect("taken");
    let refused = save_store(HistoryModule::Hexsnap, &scratch.path, AT, |_| adds(&[text(2, AT)]));
    assert!(matches!(refused, Err(StoreNotSaved::Locked(LockRefused::Held))), "{refused:?}");
    assert_eq!(std::fs::read(store_path(&scratch.path)).unwrap(), before);
    drop(lock);
    assert_eq!(saved(&scratch.path, |_| adds(&[text(2, AT)])).entries.len(), 2);
}
