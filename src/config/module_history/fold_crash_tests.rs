//! Crashes at each step of an add, a fold and a removal, and deletes that
//! fail because another program holds the file, then what the next fold
//! makes of the files left: nothing doubled, nothing lost, nothing removed
//! coming back, and never a payload no entry names.

use super::entry::{EntryBody, HistoryEntry, Payload, Screenshot, TextRead};
use super::fold::fold;
use super::fold_tests::{SNAP, a_day_after, add, order, png, text, update};
use super::history_read::read_history;
use super::purge::{PurgeScope, purge};
use super::spool::{spool_count, spool_folder, write_payload, write_record};
use super::spool_record::SpoolRecord;
use super::store_read::read_store;
use super::store_tests::{AT, entry, id, shot};
use super::{CrashPoint, PayloadKind, SIMULATED_CRASH, payload_path, store_path};
use crate::config::held_images::rename_for_tests;
use crate::config::scratch::ScratchDirectory;
use std::fs::File;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::time::Duration;

// Another program's handle that lets the file be read but not deleted.
const SHARE_READ_ONLY: u32 = 1;

/// Run `run` with a crash set at `point`; it must stop there.
fn crashed(point: CrashPoint, run: impl FnOnce()) {
    SIMULATED_CRASH.set(Some(point));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
    SIMULATED_CRASH.set(None);
    assert!(result.is_err(), "no crash at {point:?}");
}

fn held(path: &Path) -> File {
    std::fs::OpenOptions::new().read(true).share_mode(SHARE_READ_ONLY).open(path).expect("the file opens")
}

fn image_entry(counter: u16) -> HistoryEntry {
    entry(counter, AT + i64::from(counter), shot(Some(Payload::Kept { bytes: 32 }), None))
}

fn kept_image(folder: &Path, counter: u16) {
    write_payload(folder, &id(counter), PayloadKind::Image, &png(4, 4)).unwrap();
    add(folder, &image_entry(counter), u32::from(counter));
}

fn purged(folder: &Path, counter: u16) {
    let _ = purge(SNAP, folder, &[id(counter)], PurgeScope::Entries, AT, Duration::ZERO);
}

#[test]
fn an_add_cut_before_its_record_is_placed_leaves_a_payload_adopted_later_and_a_temporary_swept() {
    let scratch = ScratchDirectory::new("module_history_crash_add");
    add(&scratch.path, &text(9, false), 9);
    fold(SNAP, &scratch.path, AT).unwrap();
    let image = write_payload(&scratch.path, &id(1), PayloadKind::Image, &png(640, 480)).unwrap();
    crashed(CrashPoint::BeforeRecordRename, || {
        let _ = write_record(&scratch.path, &SpoolRecord::add(&image_entry(1), order(0)), rename_for_tests);
    });
    let temporary = spool_folder(&scratch.path).join(format!("{}-{}.ini.tmp", id(1), order(0)));
    assert!(temporary.exists() && spool_count(&scratch.path) == 0, "no record, only its temporary file");
    assert_eq!(fold(SNAP, &scratch.path, AT).unwrap().store.entries.len(), 1, "nothing read from it");
    let later = fold(SNAP, &scratch.path, a_day_after(&image)).unwrap();
    assert_eq!(later.adopted, 1);
    assert!(!temporary.exists());
    let adopted = later.store.entry(&id(1)).expect("adopted");
    assert!(matches!(adopted.body, EntryBody::Screenshot(Screenshot { width: 640, height: 480, .. })));
}

#[test]
fn a_fold_cut_after_its_save_repeats_without_doubling_anything() {
    let scratch = ScratchDirectory::new("module_history_crash_fold_saved");
    let clean = ScratchDirectory::new("module_history_crash_fold_clean");
    for folder in [&scratch.path, &clean.path] {
        add(folder, &text(1, false), 0);
        add(folder, &text(2, false), 1);
        update(folder, 1, &[("lines", "6")], 2);
    }
    fold(SNAP, &clean.path, AT).unwrap();
    crashed(CrashPoint::AfterFoldSaved, || {
        let _ = fold(SNAP, &scratch.path, AT);
    });
    assert_eq!(spool_count(&scratch.path), 3, "the records are still there");
    let repeated = fold(SNAP, &scratch.path, AT).unwrap();
    assert_eq!((repeated.folded, spool_count(&scratch.path)), (3, 0));
    assert_eq!(std::fs::read(store_path(&scratch.path)).unwrap(), std::fs::read(store_path(&clean.path)).unwrap());
}

#[test]
fn a_fold_cut_after_its_records_go_deletes_the_dropped_images_next_time() {
    let scratch = ScratchDirectory::new("module_history_crash_fold_deleted");
    for counter in 0..51 {
        kept_image(&scratch.path, counter);
    }
    crashed(CrashPoint::AfterSpoolDeleted, || {
        let _ = fold(SNAP, &scratch.path, AT);
    });
    let oldest = payload_path(&scratch.path, &id(0), PayloadKind::Image);
    let store = read_store(&scratch.path).unwrap();
    assert!(store.entry(&id(0)).unwrap().kept_payload_bytes().is_none() && oldest.exists(), "marked, not yet deleted");
    fold(SNAP, &scratch.path, AT).unwrap();
    assert!(!oldest.exists());
    assert!(payload_path(&scratch.path, &id(1), PayloadKind::Image).exists());
}

#[test]
fn a_purge_cut_at_any_step_is_hidden_at_once_and_finished_by_the_next_fold() {
    for point in [CrashPoint::AfterTombstones, CrashPoint::AfterFilesDeleted] {
        let scratch = ScratchDirectory::new(&format!("module_history_crash_purge_{point:?}"));
        kept_image(&scratch.path, 1);
        fold(SNAP, &scratch.path, AT).unwrap();
        let image = payload_path(&scratch.path, &id(1), PayloadKind::Image);
        crashed(point, || purged(&scratch.path, 1));
        let store = read_store(&scratch.path).unwrap();
        assert!(store.entry(&id(1)).is_some() && store.is_removed(&id(1)), "{point:?}: tombstoned, still in the file");
        assert!(read_history(&scratch.path, AT).unwrap().entries.is_empty(), "{point:?}: hidden");
        assert_eq!(image.exists(), point == CrashPoint::AfterTombstones, "{point:?}");
        let next = fold(SNAP, &scratch.path, a_day_after(&store_path(&scratch.path))).unwrap();
        assert!(!image.exists() && next.adopted == 0, "{point:?}: deleted, never adopted back");
        assert!(!next.store.holds(&id(1)) && next.store.is_removed(&id(1)), "{point:?}: gone, tombstone kept");
    }
}

#[test]
fn a_payload_held_open_during_a_purge_keeps_its_section_until_a_fold_can_delete_it() {
    let scratch = ScratchDirectory::new("module_history_held_payload");
    kept_image(&scratch.path, 1);
    fold(SNAP, &scratch.path, AT).unwrap();
    let image = payload_path(&scratch.path, &id(1), PayloadKind::Image);
    let holder = held(&image);
    purged(&scratch.path, 1);
    let store = read_store(&scratch.path).unwrap();
    assert!(image.exists() && store.holds(&id(1)), "never a payload without its entry");
    assert!(read_history(&scratch.path, AT).unwrap().entries.is_empty());
    fold(SNAP, &scratch.path, AT).unwrap();
    assert!(image.exists() && read_store(&scratch.path).unwrap().holds(&id(1)), "still held");
    drop(holder);
    let freed = fold(SNAP, &scratch.path, AT).unwrap();
    assert!(!image.exists() && !freed.store.holds(&id(1)));
}

#[test]
fn a_record_whose_delete_fails_never_applies_again_nor_brings_back_a_removed_entry() {
    let scratch = ScratchDirectory::new("module_history_held_record");
    let first = add(&scratch.path, &text(1, false), 0);
    let older = update(&scratch.path, 1, &[("lines", "4")], 1);
    let holders = [held(&first), held(&older)];
    fold(SNAP, &scratch.path, AT).unwrap();
    assert_eq!(spool_count(&scratch.path), 2, "both deletes failed");
    update(&scratch.path, 1, &[("lines", "7")], 2);
    let newer = fold(SNAP, &scratch.path, AT).unwrap();
    assert!(matches!(newer.store.entries[0].body, EntryBody::Text(TextRead { lines: 7, .. })), "the older update is stale");
    purged(&scratch.path, 1);
    drop(holders);
    let after = fold(SNAP, &scratch.path, AT).unwrap();
    assert_eq!((after.store.holds(&id(1)), spool_count(&scratch.path)), (false, 0));
    add(&scratch.path, &text(1, false), 3);
    update(&scratch.path, 1, &[("lines", "9")], 4);
    assert!(read_history(&scratch.path, AT).unwrap().entries.is_empty(), "a late add or update is stale");
    assert!(!fold(SNAP, &scratch.path, AT).unwrap().store.holds(&id(1)));
}
