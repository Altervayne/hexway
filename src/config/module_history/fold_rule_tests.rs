//! The fold's rules on scratch folders: two writers never overwrite each
//! other's records and their records sort by when they were written; what
//! a deleted or set-aside store does to the payloads; the merged read
//! agreeing with the fold; refused updates; the payload rule; set-aside
//! stores ranked by write time; tombstones kept and dropped; an adopted
//! payload ranked by its own time; the merged read's bound.

use super::entry::{EntryBody, Payload, Recording, Sound, TextRead};
use super::entry_fields::EntryUpdate;
use super::entry_id::RecordOrder;
use super::fold::fold;
use super::fold_tests::{SNAP, a_day_after, add, ids, png, record_file, text, update, write};
use super::history_read::{read_history, read_history_within};
use super::purge::{PurgeScope, purge};
use super::removal::TOMBSTONE_KEPT;
use super::spool::{DAY, spool_count, spool_folder, write_payload};
use super::spool_record::SpoolRecord;
use super::store_tests::{AT, entry, id, shot};
use super::{PayloadKind, payload_path, store_path};
use crate::config::scratch::ScratchDirectory;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

/// When `path` was last written, in seconds since 1970 UTC.
pub(super) fn written_at(path: &Path) -> i64 {
    a_day_after(path) - DAY - 60
}

/// Make `path` look last written `seconds` before `at`.
pub(super) fn age(path: &Path, at: i64, seconds: i64) {
    let time = UNIX_EPOCH + Duration::from_secs(u64::try_from(at - seconds).unwrap());
    std::fs::OpenOptions::new().write(true).open(path).unwrap().set_modified(time).unwrap();
}

#[test]
fn two_writers_never_overwrite_each_other_and_records_sort_by_when_they_were_written() {
    let scratch = ScratchDirectory::new("module_history_two_writers");
    let at = |writer: u32, sequence: u32| RecordOrder { written: 5_000, writer, sequence };
    let lone = write(&scratch.path, &SpoolRecord::add(&text(1, false), at(1, 3)));
    let keys = vec![("lines".to_owned(), "4".to_owned())];
    let hexway = write(&scratch.path, &SpoolRecord::update(&EntryUpdate { id: id(1), keys }, at(2, 3)));
    assert_ne!(lone, hexway);
    let again = write(&scratch.path, &SpoolRecord::add(&text(2, false), at(1, 3)));
    let taken = write(&scratch.path, &SpoolRecord::add(&text(2, false), at(1, 3)));
    assert!(again.exists() && taken.exists() && again != taken, "a taken name moves to the next sequence");
    assert_eq!(spool_count(&scratch.path), 4);
    let leftover = RecordOrder { written: 6_000, writer: 7, sequence: 20 };
    let restarted = RecordOrder { written: 7_000, writer: 8, sequence: 3 };
    for (order, lines) in [(restarted, "5"), (leftover, "2")] {
        let keys = vec![("lines".to_owned(), lines.to_owned())];
        write(&scratch.path, &SpoolRecord::update(&EntryUpdate { id: id(1), keys }, order));
    }
    let folded = fold(SNAP, &scratch.path, AT).unwrap();
    assert!(matches!(folded.store.entry(&id(1)).unwrap().body, EntryBody::Text(TextRead { lines: 5, .. })), "the newest wins");
    assert_eq!(folded.store.entries.len(), 2);
}

#[test]
fn a_deleted_store_adopts_nothing_and_its_files_go_past_the_grace() {
    let scratch = ScratchDirectory::new("module_history_deleted_store");
    write_payload(&scratch.path, &id(1), PayloadKind::Image, &png(4, 4)).unwrap();
    add(&scratch.path, &entry(1, AT, shot(Some(Payload::Kept { bytes: 32 }), None)), 0);
    write_payload(&scratch.path, &id(2), PayloadKind::Text, b"secret").unwrap();
    add(&scratch.path, &text(2, true), 1);
    fold(SNAP, &scratch.path, AT).unwrap();
    std::fs::remove_file(store_path(&scratch.path)).unwrap();
    let young = write_payload(&scratch.path, &id(3), PayloadKind::Image, &png(4, 4)).unwrap();
    let now = written_at(&young);
    let (image, kept_text) = (payload_path(&scratch.path, &id(1), PayloadKind::Image), payload_path(&scratch.path, &id(2), PayloadKind::Text));
    age(&image, now, 3 * DAY);
    age(&kept_text, now, 3 * DAY);
    let folded = fold(SNAP, &scratch.path, now).unwrap();
    assert_eq!((folded.adopted, folded.store.entries.len()), (0, 0));
    assert!(!image.exists() && !kept_text.exists(), "the person cleared the history");
    assert!(young.exists(), "a writer may be about to name it");
}

#[test]
fn a_store_set_aside_neither_adopts_nor_deletes_its_payloads_in_that_save() {
    let scratch = ScratchDirectory::new("module_history_set_aside_payloads");
    write_payload(&scratch.path, &id(1), PayloadKind::Image, &png(8, 6)).unwrap();
    add(&scratch.path, &entry(1, AT, shot(Some(Payload::Kept { bytes: 32 }), None)), 0);
    fold(SNAP, &scratch.path, AT).unwrap();
    std::fs::write(store_path(&scratch.path), b"[history]\0").unwrap();
    let image = payload_path(&scratch.path, &id(1), PayloadKind::Image);
    let set_aside = fold(SNAP, &scratch.path, a_day_after(&image)).unwrap();
    assert!(set_aside.adopted == 0 && image.exists(), "kept for the next read");
    let next = fold(SNAP, &scratch.path, a_day_after(&image)).unwrap();
    assert_eq!(next.adopted, 1, "the fresh store read cleanly");
    assert!(image.exists());
}

#[test]
fn the_merged_read_gives_what_the_fold_writes_for_an_update_ahead_of_its_add() {
    let scratch = ScratchDirectory::new("module_history_merged_ahead");
    update(&scratch.path, 1, &[("characters", "40")], 0);
    add(&scratch.path, &text(1, false), 1);
    let merged = read_history(&scratch.path, AT).unwrap();
    assert!(matches!(merged.entries[0].body, EntryBody::Text(TextRead { characters: 40, .. })));
    assert_eq!(fold(SNAP, &scratch.path, AT).unwrap().store.entries, merged.entries);
    let bounded = ScratchDirectory::new("module_history_merged_bound");
    for counter in 0..3 {
        add(&bounded.path, &text(counter, false), u32::from(counter));
    }
    let newest: Vec<_> = read_history_within(&bounded.path, AT, 2).unwrap().entries.into_iter().map(|entry| entry.id).collect();
    assert_eq!(newest, [id(1), id(2)], "the oldest record is not shown");
}

#[test]
fn an_update_that_would_break_its_entry_or_attach_a_payload_is_set_aside() {
    let scratch = ScratchDirectory::new("module_history_refused");
    let recording = Recording { file: None, width: None, height: None, duration_ms: Some(9), sound: Sound::None, recovered: false, edited: None, thumb_rev: 0 };
    add(&scratch.path, &entry(1, AT, EntryBody::Recording(recording)), 0);
    add(&scratch.path, &text(2, false), 1);
    update(&scratch.path, 1, &[("duration_ms", "")], 2);
    update(&scratch.path, 2, &[("text_kept", "true")], 3);
    update(&scratch.path, 2, &[("lines", "3")], 4);
    assert_eq!(read_history(&scratch.path, AT).unwrap().entries.len(), 2, "the merged read skips them too");
    let folded = fold(SNAP, &scratch.path, AT).unwrap();
    assert_eq!((folded.set_aside, folded.store.entries.len(), folded.store.others.len()), (2, 2, 0));
    assert!(matches!(folded.store.entry(&id(1)).unwrap().body, EntryBody::Recording(Recording { duration_ms: Some(9), .. })));
    assert!(matches!(folded.store.entry(&id(2)).unwrap().body, EntryBody::Text(TextRead { lines: 3, text_kept: false, .. })));
    assert!(spool_folder(&scratch.path).join(format!("{}.bad", record_file(1, 2))).exists());
    let late = write_payload(&scratch.path, &id(2), PayloadKind::Text, b"attached late").unwrap();
    fold(SNAP, &scratch.path, AT).unwrap();
    assert!(!late.exists(), "a payload its entry does not keep is deleted, whatever its age");
}

#[test]
fn set_aside_stores_are_ranked_by_write_time_and_the_one_just_set_aside_stays() {
    let scratch = ScratchDirectory::new("module_history_set_aside_rank");
    let probe = scratch.write("probe", b"");
    let now = written_at(&probe);
    for (name, days) in [("20300101-000000", 3), ("20300102-000000", 2), ("20300103-000000", 1)] {
        let path = scratch.write(&format!("history.ini.broken-{name}"), b"old");
        age(&path, now, days * DAY);
    }
    std::fs::write(store_path(&scratch.path), b"[history]\0").unwrap();
    fold(SNAP, &scratch.path, AT).unwrap();
    let mut kept: Vec<_> = std::fs::read_dir(&scratch.path)
        .unwrap()
        .filter_map(|item| item.ok()?.file_name().into_string().ok())
        .filter(|name| name.contains(".broken-"))
        .collect();
    kept.sort();
    let expected = ["history.ini.broken-20261109-145204", "history.ini.broken-20300102-000000", "history.ini.broken-20300103-000000"];
    assert_eq!(kept, expected, "the clock behind does not cost the newest");
}

#[test]
fn a_tombstone_outlives_every_grace_then_goes() {
    let scratch = ScratchDirectory::new("module_history_tombstone");
    add(&scratch.path, &text(1, false), 0);
    fold(SNAP, &scratch.path, AT).unwrap();
    purge(SNAP, &scratch.path, &[id(1)], PurgeScope::Entries, AT, Duration::ZERO).unwrap();
    let file = std::fs::read_to_string(store_path(&scratch.path)).unwrap();
    assert!(file.contains(&format!("removed.{} = 2026-11-09T14:52:04Z\r\n", id(1))), "{file}");
    assert!(fold(SNAP, &scratch.path, AT + TOMBSTONE_KEPT).unwrap().store.is_removed(&id(1)));
    assert!(!fold(SNAP, &scratch.path, AT + TOMBSTONE_KEPT + 1).unwrap().store.is_removed(&id(1)));
    const { assert!(TOMBSTONE_KEPT > 2 * DAY, "longer than the day an update waits and an orphan is left") };
}

#[test]
fn an_adopted_image_is_ranked_by_its_own_time_and_never_pushes_out_a_newer_one() {
    let scratch = ScratchDirectory::new("module_history_adopted_rank");
    for counter in 1..=50u16 {
        write_payload(&scratch.path, &id(counter), PayloadKind::Image, &png(4, 4)).unwrap();
        add(&scratch.path, &entry(counter, AT + i64::from(counter), shot(Some(Payload::Kept { bytes: 32 }), None)), u32::from(counter));
    }
    fold(SNAP, &scratch.path, AT).unwrap();
    let orphan = write_payload(&scratch.path, &id(99), PayloadKind::Image, &png(4, 4)).unwrap();
    let folded = fold(SNAP, &scratch.path, a_day_after(&orphan)).unwrap();
    assert_eq!(folded.adopted, 1);
    assert_eq!(folded.store.entry(&id(99)).unwrap().kept_payload_bytes(), None, "it is the oldest");
    assert!(!orphan.exists() && payload_path(&scratch.path, &id(1), PayloadKind::Image).exists());
}

#[test]
fn a_whole_clear_reaches_every_copy_and_a_scoped_one_only_its_own() {
    for scope in [PurgeScope::Everything, PurgeScope::Entries] {
        let scratch = ScratchDirectory::new(&format!("module_history_clear_{scope:?}"));
        for counter in 1..=2 {
            write_payload(&scratch.path, &id(counter), PayloadKind::Image, &png(4, 4)).unwrap();
            add(&scratch.path, &entry(counter, AT, shot(Some(Payload::Kept { bytes: 32 }), None)), u32::from(counter));
        }
        fold(SNAP, &scratch.path, AT).unwrap();
        let gathered: Vec<_> = read_history(&scratch.path, AT).unwrap().entries.into_iter().map(|entry| entry.id).collect();
        write_payload(&scratch.path, &id(3), PayloadKind::Image, &png(4, 4)).unwrap();
        add(&scratch.path, &entry(3, AT, shot(Some(Payload::Kept { bytes: 32 }), None)), 3);
        let stray = write_payload(&scratch.path, &id(7), PayloadKind::Text, b"left by a crash").unwrap();
        let young = write_payload(&scratch.path, &id(8), PayloadKind::Image, &png(4, 4)).unwrap();
        let bad = spool_folder(&scratch.path).join(format!("{}.bad", record_file(9, 9)));
        std::fs::write(&bad, b"").unwrap();
        let broken = scratch.write("history.ini.broken-20261101-000000", b"damaged");
        let now = written_at(&young);
        age(&stray, now, 600);
        purge(SNAP, &scratch.path, &gathered, scope, now, Duration::ZERO).unwrap();
        assert_eq!(ids(&scratch.path), [id(3).to_string()], "{scope:?}: the later add is spared");
        assert!(payload_path(&scratch.path, &id(3), PayloadKind::Image).exists() && young.exists(), "{scope:?}");
        assert!(!payload_path(&scratch.path, &id(1), PayloadKind::Image).exists(), "{scope:?}");
        let everything = scope == PurgeScope::Everything;
        assert_eq!((stray.exists(), bad.exists(), broken.exists()), (!everything, !everything, !everything), "{scope:?}");
    }
}
