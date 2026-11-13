//! The held list and its neighbours on scratch folders: updates written
//! while the clock stepped back still land; a leftover add whose delete
//! keeps failing never brings back a removed entry, days later; a record
//! that cannot be read keeps a deleted store's payloads; an update for an
//! entry of a newer kind is kept; and a clock past the calendar's years
//! still removes.

use super::entry::{EntryBody, Payload};
use super::entry_fields::EntryUpdate;
use super::entry_id::RecordOrder;
use super::fold::fold;
use super::fold_rule_tests::{age, written_at};
use super::fold_tests::{SNAP, add, png, text, write};
use super::purge::{PurgeScope, purge};
use super::removal::TOMBSTONE_KEPT;
use super::spool::{DAY, spool_count, write_payload};
use super::spool_record::SpoolRecord;
use super::store_read::read_store;
use super::store_tests::{AT, entry, id, shot};
use super::{PayloadKind, payload_path, store_path};
use crate::config::scratch::ScratchDirectory;
use std::fs::File;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::time::Duration;

/// Open `path` as another program would, sharing only `share`.
fn held_open(path: &Path, share: u32) -> File {
    std::fs::OpenOptions::new().read(true).share_mode(share).open(path).expect("the file opens")
}

fn set(counter: u16, key: &str, value: &str, order: RecordOrder) -> SpoolRecord {
    let keys = vec![(key.to_owned(), value.to_owned())];
    SpoolRecord::update(&EntryUpdate { id: id(counter), keys }, order)
}

#[test]
fn updates_written_while_the_clock_stepped_back_both_land() {
    let scratch = ScratchDirectory::new("module_history_clock_back");
    add(&scratch.path, &text(1, false), 0);
    write(&scratch.path, &set(1, "lines", "4", RecordOrder { written: 1_000, writer: 9, sequence: 1 }));
    fold(SNAP, &scratch.path, AT).unwrap();
    write(&scratch.path, &set(1, "characters", "9", RecordOrder { written: 998, writer: 9, sequence: 2 }));
    let folded = fold(SNAP, &scratch.path, AT).unwrap();
    let EntryBody::Text(read) = folded.store.entries[0].body else { panic!("a text entry") };
    assert_eq!((read.lines, read.characters), (4, 9));
    assert!(folded.store.held.is_empty(), "nothing left to list");
}

#[test]
fn a_leftover_add_whose_delete_keeps_failing_never_brings_back_a_removed_entry() {
    let scratch = ScratchDirectory::new("module_history_leftover_add");
    let record = add(&scratch.path, &text(1, false), 0);
    let holder = held_open(&record, 1);
    let folded = fold(SNAP, &scratch.path, AT).unwrap();
    assert_eq!(folded.store.held.len(), 1, "applied, its delete failed, so it is listed");
    purge(SNAP, &scratch.path, &[id(1)], PurgeScope::Entries, AT, Duration::ZERO).unwrap();
    let later = AT + TOMBSTONE_KEPT + DAY;
    let still = fold(SNAP, &scratch.path, later).unwrap();
    assert!(!still.store.holds(&id(1)) && still.store.is_removed(&id(1)), "the tombstone stays while its record does");
    drop(holder);
    let done = fold(SNAP, &scratch.path, later).unwrap();
    assert_eq!(spool_count(&scratch.path), 0);
    assert!(!done.store.holds(&id(1)) && !done.store.is_removed(&id(1)) && done.store.held.is_empty(), "nothing of it left");
    assert!(read_store(&scratch.path).unwrap().entries.is_empty());
}

#[test]
fn a_record_that_cannot_be_read_keeps_a_deleted_store_s_payloads() {
    let scratch = ScratchDirectory::new("module_history_unsure");
    write_payload(&scratch.path, &id(1), PayloadKind::Image, &png(4, 4)).unwrap();
    add(&scratch.path, &entry(1, AT, shot(Some(Payload::Kept { bytes: 32 }), None)), 0);
    fold(SNAP, &scratch.path, AT).unwrap();
    std::fs::remove_file(store_path(&scratch.path)).unwrap();
    let image = payload_path(&scratch.path, &id(1), PayloadKind::Image);
    let record = add(&scratch.path, &text(5, false), 1);
    let now = written_at(&record);
    age(&image, now, 3 * DAY);
    let holder = held_open(&record, 0);
    let waited = fold(SNAP, &scratch.path, now).unwrap();
    assert!(image.exists() && waited.folded == 0, "the record it cannot read may name it");
    assert!(!store_path(&scratch.path).exists() && spool_count(&scratch.path) == 1, "nothing folded yet");
    drop(holder);
    let folded = fold(SNAP, &scratch.path, now).unwrap();
    assert!(!image.exists() && folded.adopted == 0, "once every record reads, nothing names it");
    assert_eq!(folded.store.entries.len(), 1);
}

#[test]
fn an_update_for_an_entry_of_a_newer_kind_is_kept_in_its_section() {
    let scratch = ScratchDirectory::new("module_history_downgrade");
    let file = "[history]\r\nschema = 1\r\n\r\n[entry.20261109-145204-00001a2c-0001]\r\nkind = hologram\r\n\
                created = 2026-11-09T14:52:04Z\r\nglow = 1\r\n";
    std::fs::write(store_path(&scratch.path), file).unwrap();
    write(&scratch.path, &set(1, "glow", "5", RecordOrder { written: 1, writer: 9, sequence: 0 }));
    let folded = fold(SNAP, &scratch.path, AT).unwrap();
    assert_eq!((folded.folded, folded.store.others.len()), (1, 1));
    let text = std::fs::read_to_string(store_path(&scratch.path)).unwrap();
    assert!(text.contains("kind = hologram\r\ncreated = 2026-11-09T14:52:04Z\r\nglow = 5\r\n"), "{text}");
}

#[test]
fn a_clock_past_the_calendar_s_years_still_removes() {
    let scratch = ScratchDirectory::new("module_history_clock_ahead");
    add(&scratch.path, &text(1, false), 0);
    fold(SNAP, &scratch.path, AT).unwrap();
    let ahead = 7_289_654_400 + 10 * DAY;
    let purged = purge(SNAP, &scratch.path, &[id(1)], PurgeScope::Entries, ahead, Duration::ZERO).expect("removed");
    assert_eq!(purged.removed, 1);
    let text = std::fs::read_to_string(store_path(&scratch.path)).unwrap();
    assert!(text.contains(&format!("removed.{} = 2200-12-31T23:59:59Z\r\n", id(1))), "{text}");
    assert!(read_store(&scratch.path).unwrap().entries.is_empty());
}
