//! The spool and the fold on scratch folders: records folded and deleted,
//! updates before their add and after their entry is gone, the same record
//! folded twice, a held lock, the fold threshold, record files that do not
//! read, values the store would refuse, orphan adoption, the caps with the
//! files they delete, the merged read, stores set aside, and purges.

use super::entry::{EntryBody, FileReference, HistoryEntry, Payload, Screenshot, TextRead};
use super::entry_fields::EntryUpdate;
use super::fold::fold;
use super::history_read::read_history;
use super::purge::{PURGE_PAUSE, PURGE_TRIES, purge};
use super::entry_id::RecordOrder;
use super::purge::PurgeScope;
use super::spool::{DAY, FOLD_AT, spool_count, spool_folder, write_payload, write_record};
use super::spool_record::{SpoolRecord, next_order};
use super::store_read::{StoreCondition, read_store};
use super::store_save::StoreNotSaved;
use super::store_tests::{AT, entry, id, shot};
use super::thumbnails::{master_path, write_master};
use super::{HistoryModule, PayloadKind, payload_path, store_path};
use crate::config::held_images::rename_for_tests;
use crate::config::scratch::ScratchDirectory;
use crate::config::write_lock::{LockRefused, WriteLock};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

pub(super) const SNAP: HistoryModule = HistoryModule::Hexsnap;
// The writer every test record comes from, unless a test says otherwise.
const WRITER: u32 = 0x1A2C;

pub(super) fn text(counter: u16, kept: bool) -> HistoryEntry {
    entry(counter, AT + i64::from(counter), EntryBody::Text(TextRead { characters: 1, lines: 1, text_kept: kept, too_long: false }))
}

/// The order of the test writer's record `sequence`, written that many
/// milliseconds after `AT`.
pub(super) fn order(sequence: u32) -> RecordOrder {
    RecordOrder { written: u64::try_from(AT).unwrap() * 1000 + u64::from(sequence), writer: WRITER, sequence }
}

/// Write `record` with the tests' never-replace rename.
pub(super) fn write(folder: &Path, record: &SpoolRecord) -> PathBuf {
    write_record(folder, record, rename_for_tests).expect("written")
}

pub(super) fn add(folder: &Path, entry: &HistoryEntry, sequence: u32) -> PathBuf {
    write(folder, &SpoolRecord::add(entry, order(sequence)))
}

pub(super) fn update(folder: &Path, counter: u16, keys: &[(&str, &str)], sequence: u32) -> PathBuf {
    let keys = keys.iter().map(|(key, value)| ((*key).to_owned(), (*value).to_owned())).collect();
    write(folder, &SpoolRecord::update(&EntryUpdate { id: id(counter), keys }, order(sequence)))
}

/// A day and a bit after `path` was last written: old enough to sweep.
pub(super) fn a_day_after(path: &Path) -> i64 {
    let written = std::fs::metadata(path).unwrap().modified().unwrap().duration_since(UNIX_EPOCH).unwrap();
    i64::try_from(written.as_secs()).unwrap() + DAY + 60
}

/// A PNG's first bytes, `width` by `height`, and some more.
pub(super) fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0, 1, 2, 3]);
    bytes
}

/// The file name of entry `counter`'s record `sequence`.
pub(super) fn record_file(counter: u16, sequence: u32) -> String {
    format!("{}-{}.ini", id(counter), order(sequence))
}

pub(super) fn ids(folder: &Path) -> Vec<String> {
    read_store(folder).unwrap().every_entry().into_iter().map(|(id, _)| id.to_string()).collect()
}

#[test]
fn records_fold_into_the_store_and_leave_the_spool_and_the_merged_read_sees_them_before() {
    let scratch = ScratchDirectory::new("module_history_fold");
    let first = entry(1, AT, shot(None, None));
    add(&scratch.path, &first, 0);
    add(&scratch.path, &text(2, false), 1);
    update(&scratch.path, 1, &[("file", r"D:\Shots\a.png"), ("size", "10"), ("written", "7")], 2);
    let merged = read_history(&scratch.path, AT).unwrap();
    assert_eq!(merged.entries.len(), 2);
    assert_eq!(read_store(&scratch.path).unwrap().condition, StoreCondition::Absent, "a read never writes");
    let folded = fold(SNAP, &scratch.path, AT).expect("folded");
    assert_eq!((folded.folded, folded.waiting, spool_count(&scratch.path)), (3, 0, 0));
    assert_eq!(folded.store.entries, merged.entries, "the fold gives what the merged read showed");
    let EntryBody::Screenshot(screenshot) = &folded.store.entries[0].body else { panic!("a screenshot") };
    assert_eq!(screenshot.file.as_ref().map(|file| file.path.clone()), Some(PathBuf::from(r"D:\Shots\a.png")));
    let again = fold(SNAP, &scratch.path, AT).unwrap();
    assert_eq!((again.folded, again.store), (0, folded.store), "nothing to fold writes nothing new");
}

#[test]
fn an_update_ahead_of_its_add_applies_with_it_and_one_for_a_gone_entry_waits_a_day() {
    let scratch = ScratchDirectory::new("module_history_fold_updates");
    update(&scratch.path, 5, &[("characters", "9")], 0);
    let waiting = fold(SNAP, &scratch.path, AT).unwrap();
    assert_eq!((waiting.folded, waiting.waiting, spool_count(&scratch.path)), (0, 1, 1), "kept for its add");
    assert!(!std::fs::read_to_string(store_path(&scratch.path)).unwrap_or_default().contains(id(5).as_str()), "no stub");
    add(&scratch.path, &text(5, false), 1);
    let applied = fold(SNAP, &scratch.path, AT).unwrap();
    assert!(matches!(applied.store.entries[0].body, EntryBody::Text(TextRead { characters: 9, .. })));
    assert_eq!(spool_count(&scratch.path), 0);

    update(&scratch.path, 6, &[("characters", "3")], 2);
    assert_eq!(fold(SNAP, &scratch.path, AT + DAY - 1).unwrap().waiting, 1);
    let dropped = fold(SNAP, &scratch.path, AT + 2 * DAY).unwrap();
    assert_eq!((dropped.folded, dropped.waiting, spool_count(&scratch.path)), (1, 0, 0), "a day on, its entry is gone");
    assert_eq!(ids(&scratch.path), [id(5).to_string()]);
}

#[test]
fn the_same_records_folded_twice_give_the_same_store() {
    let scratch = ScratchDirectory::new("module_history_fold_twice");
    let paths = [add(&scratch.path, &text(1, false), 0), update(&scratch.path, 1, &[("lines", "4")], 1)];
    let kept: Vec<_> = paths.iter().map(|path| std::fs::read(path).unwrap()).collect();
    fold(SNAP, &scratch.path, AT).unwrap();
    let once = std::fs::read(store_path(&scratch.path)).unwrap();
    for (path, bytes) in paths.iter().zip(&kept) {
        std::fs::write(path, bytes).unwrap();
    }
    let twice = fold(SNAP, &scratch.path, AT).unwrap();
    assert_eq!(twice.folded, 2);
    assert_eq!(std::fs::read(store_path(&scratch.path)).unwrap(), once);
    assert_eq!(spool_count(&scratch.path), 0);
}

#[test]
fn a_fold_while_another_writer_holds_the_store_is_skipped_and_loses_nothing() {
    let scratch = ScratchDirectory::new("module_history_fold_locked");
    add(&scratch.path, &text(1, false), 0);
    let other = WriteLock::take(&store_path(&scratch.path)).expect("taken");
    let skipped = fold(SNAP, &scratch.path, AT);
    assert!(matches!(skipped, Err(StoreNotSaved::Locked(LockRefused::Held))), "{skipped:?}");
    let refused = purge(SNAP, &scratch.path, &[id(1)], PurgeScope::Entries, AT, Duration::ZERO);
    assert!(matches!(refused, Err(StoreNotSaved::Locked(LockRefused::Held))), "after {PURGE_TRIES} tries");
    assert_eq!(spool_count(&scratch.path), 1);
    drop(other);
    assert_eq!(fold(SNAP, &scratch.path, AT).unwrap().store.entries.len(), 1);
}

#[test]
fn the_writer_folds_at_32_records() {
    let scratch = ScratchDirectory::new("module_history_fold_at");
    let first = next_order(1);
    for counter in 0..32u16 {
        let order = next_order(1);
        assert!(order > first && order.writer == std::process::id(), "a process's sequence only grows");
        write(&scratch.path, &SpoolRecord::add(&text(counter, false), order));
    }
    assert_eq!(spool_count(&scratch.path), FOLD_AT);
    assert_eq!(fold(SNAP, &scratch.path, AT).unwrap().store.entries.len(), 32);
}

#[test]
fn record_files_that_do_not_read_are_set_aside_and_temporaries_swept_after_a_day() {
    let scratch = ScratchDirectory::new("module_history_fold_torn");
    let spool = spool_folder(&scratch.path);
    std::fs::create_dir_all(&spool).unwrap();
    let empty = spool.join(record_file(1, 0));
    std::fs::write(&empty, b"").unwrap();
    let faulted = spool.join(record_file(2, 1));
    std::fs::write(&faulted, b"[add]\r\nkind = text\r\nno equals\r\n").unwrap();
    let future = spool.join(record_file(3, 2));
    std::fs::write(&future, b"[move]\r\nto = elsewhere\r\n").unwrap();
    let half = spool.join(format!("{}.tmp", record_file(4, 3)));
    std::fs::write(&half, b"[add]\r\nkind = te").unwrap();
    let both = spool.join(record_file(6, 5));
    std::fs::write(&both, b"[add]\r\nkind = text\r\n[update]\r\nlines = 2\r\n").unwrap();
    add(&scratch.path, &text(5, false), 4);
    let folded = fold(SNAP, &scratch.path, AT).unwrap();
    assert_eq!((folded.set_aside, folded.folded, folded.store.entries.len()), (3, 1, 1));
    for bad in [&empty, &faulted, &both] {
        assert!(spool.join(format!("{}.bad", bad.file_name().unwrap().to_str().unwrap())).exists(), "{bad:?}");
    }
    assert!(future.exists() && half.exists(), "a newer format waits; a young temporary file stays");
    assert_eq!(fold(SNAP, &scratch.path, AT).unwrap().set_aside, 0, "said once");
    fold(SNAP, &scratch.path, a_day_after(&half)).unwrap();
    assert!(!half.exists() && future.exists());
}

#[test]
fn values_the_store_would_refuse_are_left_out_and_never_spoil_the_other_records() {
    let scratch = ScratchDirectory::new("module_history_fold_values");
    add(&scratch.path, &text(1, false), 0);
    let spool = spool_folder(&scratch.path);
    let hand = "[update]\r\ncharacters =   7  \r\nlines = 2\t3\r\nbad key = 1\r\nlanguage = fr\r\n";
    std::fs::write(spool.join(record_file(1, 1)), hand).unwrap();
    update(&scratch.path, 1, &[("lines", " 5 "), ("note", "a\nb")], 2);
    let folded = fold(SNAP, &scratch.path, AT).unwrap();
    assert!(matches!(folded.store.entries[0].body, EntryBody::Text(TextRead { characters: 7, lines: 5, .. })));
    let file = std::fs::read_to_string(store_path(&scratch.path)).unwrap();
    assert!(file.contains("language = fr\r\n") && !file.contains("bad key") && !file.contains("note"), "{file}");
}

#[test]
fn an_orphan_payload_a_day_old_is_adopted_back_and_a_young_one_waits() {
    let scratch = ScratchDirectory::new("module_history_fold_orphans");
    let image = write_payload(&scratch.path, &id(1), PayloadKind::Image, &png(1280, 720)).unwrap();
    write_payload(&scratch.path, &id(2), PayloadKind::Text, b"line one\nline two").unwrap();
    let garbage = write_payload(&scratch.path, &id(3), PayloadKind::Image, b"not a picture at all, no").unwrap();
    assert_eq!(fold(SNAP, &scratch.path, AT).unwrap().adopted, 0, "young orphans wait");
    let adopted = fold(SNAP, &scratch.path, a_day_after(&image)).unwrap();
    assert_eq!(adopted.adopted, 2);
    let shot = adopted.store.entry(&id(1)).expect("adopted");
    assert_eq!(shot.created, AT);
    let EntryBody::Screenshot(screenshot) = &shot.body else { panic!("a screenshot") };
    assert_eq!((screenshot.width, screenshot.height, screenshot.payload), (1280, 720, Some(Payload::Kept { bytes: 32 })));
    assert_eq!(adopted.store.entry(&id(2)).unwrap().body, EntryBody::Text(TextRead { characters: 17, lines: 2, text_kept: true, too_long: false }));
    assert!(garbage.exists() && adopted.store.entry(&id(3)).is_none(), "a file that does not read is left alone");
}

#[test]
fn the_caps_in_a_fold_mark_the_store_first_then_delete_the_files() {
    let scratch = ScratchDirectory::new("module_history_fold_caps");
    let images: Vec<PathBuf> = (0..52u16)
        .map(|counter| {
            let path = write_payload(&scratch.path, &id(counter), PayloadKind::Image, &png(4, 4)).unwrap();
            add(&scratch.path, &entry(counter, AT + i64::from(counter), shot(Some(Payload::Kept { bytes: 32 }), None)), u32::from(counter));
            write_master(&scratch.path, &id(counter), 0, &png(4, 4)).unwrap();
            path
        })
        .collect();
    let folded = fold(SNAP, &scratch.path, AT).unwrap();
    assert_eq!(folded.store.entries.len(), 52, "entries stay");
    let gone: Vec<_> = images.iter().map(|path| !path.exists()).collect();
    assert_eq!(gone.iter().filter(|gone| **gone).count(), 2);
    assert!(gone[0] && gone[1], "the two oldest images");
    let masters: Vec<_> = (0..52u16).map(|counter| master_path(&scratch.path, &id(counter), 0).exists()).collect();
    assert!(!masters[0] && !masters[1], "an image no longer kept keeps no thumbnail either");
    assert_eq!(masters.iter().filter(|kept| **kept).count(), 50, "the kept images keep theirs");
    assert!(matches!(folded.store.entries[0].body, EntryBody::Screenshot(Screenshot { payload: Some(Payload::Dropped), .. })));

    let measures = ScratchDirectory::new("module_history_fold_count_cap");
    for counter in 0..201u16 {
        write_payload(&measures.path, &id(counter), PayloadKind::Text, b"kept").unwrap();
        add(&measures.path, &text(counter, true), u32::from(counter));
    }
    let added = fold(HistoryModule::Hexspan, &measures.path, AT).unwrap();
    assert_eq!((added.evicted, added.store.entries.len()), (0, 201), "a fold never removes what it adds");
    let capped = fold(HistoryModule::Hexspan, &measures.path, AT).unwrap();
    assert_eq!((capped.evicted, capped.store.entries.len()), (1, 200));
    assert!(capped.store.entry(&id(0)).is_none() && !payload_path(&measures.path, &id(0), PayloadKind::Text).exists());
    assert!(payload_path(&measures.path, &id(1), PayloadKind::Text).exists());
}

#[test]
fn a_purge_folds_first_spares_a_later_add_and_never_touches_a_capture_file() {
    let scratch = ScratchDirectory::new("module_history_purge");
    let capture = scratch.write("Screenshot.png", &png(2, 2));
    let file = FileReference { path: capture.clone(), size: 32, written: 1, file_id: None, volume: None };
    add(&scratch.path, &entry(1, AT, shot(None, Some(file))), 0);
    write_payload(&scratch.path, &id(2), PayloadKind::Image, &png(2, 2)).unwrap();
    add(&scratch.path, &entry(2, AT + 1, shot(Some(Payload::Kept { bytes: 32 }), None)), 1);
    fold(SNAP, &scratch.path, AT).unwrap();
    let thumbnails = scratch.path.join("thumbnails");
    std::fs::create_dir_all(&thumbnails).unwrap();
    let thumbnail = thumbnails.join(format!("{}-0.png", id(2)));
    std::fs::write(&thumbnail, png(1, 1)).unwrap();
    let gathered = read_history(&scratch.path, AT).unwrap().every_entry().into_iter().map(|(id, _)| id).collect::<Vec<_>>();
    add(&scratch.path, &text(3, false), 2);
    let purged = purge(SNAP, &scratch.path, &gathered, PurgeScope::Entries, AT, PURGE_PAUSE).unwrap();
    assert_eq!(purged.removed, 2);
    assert_eq!(ids(&scratch.path), [id(3).to_string()], "the later add stays");
    assert!(!payload_path(&scratch.path, &id(2), PayloadKind::Image).exists() && !thumbnail.exists());
    assert!(capture.exists(), "the capture file stays");
}

#[test]
fn a_store_over_8_mb_is_set_aside_whole() {
    let large = ScratchDirectory::new("module_history_over_cap");
    std::fs::write(store_path(&large.path), vec![b';'; 8 * 1024 * 1024 + 1]).unwrap();
    assert_eq!(read_store(&large.path).unwrap().condition, StoreCondition::Broken);
    add(&large.path, &text(1, false), 0);
    assert_eq!(fold(SNAP, &large.path, AT).unwrap().store.entries.len(), 1);
    assert_eq!(std::fs::metadata(large.path.join("history.ini.broken-20261109-145204")).unwrap().len(), 8 * 1024 * 1024 + 1);
}
