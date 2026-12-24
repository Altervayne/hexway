//! The bytes of an item, its formats and the index: round trips, every cut and
//! flipped byte, lengths that lie, and what a newer build wrote.

use super::contents::{ClockMarks, ClockMove, Contents, Entry, StoreCondition, TAG_ITEM};
use super::formats_codec::{StoredFile, StoredFormat, decode as decode_formats, encode as encode_formats};
use super::index_codec;
use super::sealer::Sealer;
use super::stored_item::{decode as decode_item, encode as encode_item};
use super::tagged::{Malformed, Record, push, records};
use super::test_store::{item, sealer};
use crate::hexboard::{Item, Kind, Limits};

const ID: u64 = 0x0123_4567_89ab_cdef;

fn full_item() -> Item {
    Item {
        id: ID,
        kind: Kind::Image,
        copied: 1,
        copies: u32::MAX,
        pinned: true,
        bytes: u64::MAX,
        names: vec!["a.txt".to_owned(), String::new(), "\u{e9}.png".to_owned()],
        dimensions: Some((3840, 2160)),
        ..item(u64::MAX)
    }
}

fn full_formats() -> Vec<StoredFormat> {
    vec![
        StoredFormat::Text("caf\u{e9}\r\n".to_owned()),
        StoredFormat::Html { document: "<p>\u{e9}<b>x</b></p>".to_owned(), fragment: 3..13 },
        StoredFormat::Rtf(vec![0, 255, 7]),
        StoredFormat::Png(Vec::new()),
        StoredFormat::Files(vec![
            // A lone surrogate, which no text holds.
            StoredFile { path: vec![0x43, 0x3A, 0x5C, 0xD800], directory: true, bytes: 0 },
            StoredFile { path: vec![0x44], directory: false, bytes: u64::MAX },
        ]),
    ]
}

fn index_with(items: Vec<Item>) -> Contents {
    let mut contents = Contents::holding_nothing(StoreCondition::Read);
    contents.entries = items.into_iter().map(|item| Entry::new(item, Vec::new())).collect();
    contents.classifier = 3;
    contents
}

fn index_bytes(schema: u16, body: &[u8]) -> Vec<u8> {
    let mut bytes = b"HXBX".to_vec();
    bytes.extend(schema.to_le_bytes());
    bytes.push(3);
    let sealed = sealer().seal(body, &bytes).unwrap();
    [bytes, sealed].concat()
}

#[test]
fn an_item_and_every_format_round_trip_and_no_cut_reads_past_its_end() {
    for item in [full_item(), item(5)] {
        let bytes = encode_item(&item, &[]).unwrap();
        assert_eq!(decode_item(&bytes), Ok((item, Vec::new())));
        for end in 0..bytes.len() {
            let _ = decode_item(&bytes[..end]);
        }
    }
    let bytes = encode_formats(&full_formats()).unwrap();
    assert_eq!(decode_formats(&bytes).unwrap(), full_formats());
    for end in 0..bytes.len() {
        let read = decode_formats(&bytes[..end]);
        assert!(read.is_err() || read.unwrap().len() < full_formats().len(), "cut at {end}");
    }
}

#[test]
fn a_length_or_a_fragment_past_the_end_is_malformed() {
    let mut long = 1u16.to_le_bytes().to_vec();
    long.extend(u32::MAX.to_le_bytes());
    long.extend(b"few");
    assert_eq!(records(&long), Err(Malformed));
    let html = |start: u64, end: u64| {
        let value = [&start.to_le_bytes()[..], &end.to_le_bytes(), "\u{e9}x".as_bytes()].concat();
        let mut bytes = Vec::new();
        push(&mut bytes, 2, &value).unwrap();
        decode_formats(&bytes)
    };
    assert!(html(0, 3).is_ok());
    for (start, end) in [(0, 4), (3, 2), (1, 3), (u64::MAX, u64::MAX), (0, u64::MAX)] {
        assert_eq!(html(start, end), Err(Malformed), "{start}..{end}");
    }
    let outside = StoredFormat::Html { document: "x".to_owned(), fragment: 0..2 };
    assert_eq!(encode_formats(&[outside]), Err(Malformed));
}

#[test]
fn an_index_round_trips_and_any_changed_or_cut_byte_is_damage() {
    let written = index_with(vec![full_item(), item(5)]);
    let bytes = index_codec::encode(&written, &sealer()).unwrap();
    let read = index_codec::decode(&bytes, &sealer()).unwrap().expect("it reads");
    assert_eq!((&read.entries, read.classifier, read.condition), (&written.entries, 3, StoreCondition::Read));
    for at in 0..bytes.len() {
        assert!(index_codec::decode(&bytes[..at], &sealer()).unwrap().is_none(), "cut at {at}");
        let mut flipped = bytes.clone();
        flipped[at] ^= 0x80;
        let read = index_codec::decode(&flipped, &sealer()).unwrap();
        // A flipped schema may state a newer one: read only, never damage.
        assert!(read.is_none_or(|read| read.condition == StoreCondition::Newer && read.entries.is_empty()), "flip at {at}");
    }
}

#[test]
fn an_index_keeps_the_limits_the_clock_and_the_items_set_aside() {
    let mut written = index_with(Vec::new());
    written.applied = Some(Limits { max_items: 1, max_age_days: 2, max_total_bytes: u64::MAX });
    written.aside.extend([(7, 8), (9, 10)]);
    let moved = Some(ClockMove { at: 5, ran: 6 });
    for (before, right_for, moved) in [(None, 0, None), (Some(3), 7, None), (Some(3), 0, moved), (None, 0, moved)] {
        written.clock = Some(ClockMarks { seen: 4, before, right_for, moved });
        let read = index_codec::decode(&index_codec::encode(&written, &sealer()).unwrap(), &sealer()).unwrap().unwrap();
        assert_eq!((read.applied, read.clock, &read.aside), (written.applied, written.clock, &written.aside));
    }
}

#[test]
fn what_an_index_holds_that_is_not_known_is_written_back_as_it_was() {
    let mut known = Vec::new();
    push(&mut known, 900, b"a newer field").unwrap();
    let known = [encode_item(&item(5), &[]).unwrap(), known].concat();
    // An item of a kind this build does not have.
    let mut strange = encode_item(&item(6), &[]).unwrap();
    push(&mut strange, 2, &[200]).unwrap();
    let mut body = Vec::new();
    push(&mut body, TAG_ITEM, &known).unwrap();
    push(&mut body, 77, b"a newer record").unwrap();
    push(&mut body, TAG_ITEM, &strange).unwrap();

    let mut read = index_codec::decode(&index_bytes(1, &body), &sealer()).unwrap().expect("it reads");
    assert_eq!(read.entries.len(), 1);
    read.entries[0].item.pinned = true;
    let rewritten = index_codec::encode(&read, &sealer()).unwrap();
    let again = index_codec::decode(&rewritten, &sealer()).unwrap().unwrap();
    assert!(again.entries[0].item.pinned);
    assert_eq!(again.entries[0].others, [Record { tag: 900, value: b"a newer field".to_vec() }]);
    let others = [
        Record { tag: 77, value: b"a newer record".to_vec() },
        Record { tag: TAG_ITEM, value: strange },
    ];
    assert_eq!(again.others, others);
}

#[test]
fn a_newer_schema_lists_what_reads_and_says_so() {
    let mut body = Vec::new();
    push(&mut body, TAG_ITEM, &encode_item(&item(5), &[]).unwrap()).unwrap();
    let bytes = index_bytes(2, &body);
    assert!(index_codec::is_newer(&bytes));
    let read = index_codec::decode(&bytes, &sealer()).unwrap().unwrap();
    assert_eq!((read.condition, read.entries.len()), (StoreCondition::Newer, 1));
    let changed = index_codec::decode(&index_bytes(2, b"another layout"), &sealer()).unwrap().unwrap();
    assert_eq!((changed.condition, changed.entries.len()), (StoreCondition::Newer, 0));
}

#[test]
fn a_debug_line_never_shows_what_was_copied() {
    let private = Item { head: "zebra".to_owned(), names: vec!["zebra".to_owned()], source: Some("zebra".to_owned()), ..item(5) };
    let bytes = b"zebra".to_vec();
    let entry = Entry::new(private, vec![Record { tag: 900, value: bytes.clone() }]);
    let mut contents = Contents::holding_nothing(StoreCondition::Read);
    contents.others = entry.others.clone();
    contents.entries = vec![entry];
    let file = StoredFile { path: "zebra".encode_utf16().collect(), directory: false, bytes: 1 };
    let formats = [
        StoredFormat::Text("zebra".to_owned()),
        StoredFormat::Html { document: "zebra".to_owned(), fragment: 0..5 },
        StoredFormat::Rtf(bytes.clone()),
        StoredFormat::Png(bytes.clone()),
        StoredFormat::Files(vec![file.clone()]),
    ];
    let shown = format!("{contents:?} {contents:#?} {formats:?} {file:?}");
    // Bytes would show as numbers.
    for private in ["zebra", &format!("{bytes:?}"), "122"] {
        assert!(!shown.contains(private), "{shown}");
    }
    assert!(shown.contains("Text(5)") && shown.contains("Record(900, 5 bytes)"), "{shown}");
}
