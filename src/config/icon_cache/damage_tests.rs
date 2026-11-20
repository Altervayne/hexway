//! Damage of every shape read back on scratch folders: a cut at every byte,
//! every head field flipped, an absurd size, a key written twice, a changed
//! pixel and a bad header read as fewer entries, never as a wrong one and
//! never as a panic.

use super::format::{HEAD_BYTES, HEADER_BYTES};
use super::pack_tests::{Written, head_starts, read_all, rewrite_field, three_entry_pack};
use super::{ICON_PACK_CAP, IconPack};
use crate::config::scratch::ScratchDirectory;
use std::collections::BTreeSet;
use std::path::Path;

// Where the fields of an entry head sit, from the head's first byte.
const PIXELS_AT: usize = 20;
const WIDTH_AT: usize = 40;
const LENGTH_AT: usize = 64;
const HEAD_FIELDS: [usize; 13] = [0, 8, 16, 20, 24, 32, 40, 44, 48, 56, 60, 64, 68];

/// Whatever `path` reads as holds no entry but the ones written, each with
/// its own facts and pixels; returns the keys whose pixels read back.
fn assert_nothing_wrong(path: &Path, written: &Written, case: &str) -> BTreeSet<u64> {
    let (pack, pixels) = read_all(path);
    for (key, read) in &pixels {
        let (_, facts, bytes) = written.iter().find(|(written_key, ..)| written_key == key).expect(case);
        assert_eq!(pack.facts(*key), Some(facts), "{case}");
        assert_eq!((read.width, read.height, &read.bytes), (facts.width, facts.height, bytes), "{case}");
    }
    assert!(pack.entry_count() <= written.len(), "{case}");
    pixels.keys().copied().collect()
}

#[test]
fn a_cut_at_every_byte_never_panics_and_never_yields_a_wrong_entry() {
    let scratch = ScratchDirectory::new("icon_pack_truncation");
    let (path, written) = three_entry_pack(&scratch);
    let whole = std::fs::read(&path).unwrap();
    let cut_path = scratch.path.join("cut").join("icons.bin");
    std::fs::create_dir_all(cut_path.parent().unwrap()).unwrap();
    for length in 0..whole.len() {
        std::fs::write(&cut_path, &whole[..length]).unwrap();
        let read = assert_nothing_wrong(&cut_path, &written, &format!("cut at {length}"));
        assert!(read.len() < 3, "a cut file never reads whole, cut at {length}");
    }
    std::fs::write(&cut_path, &whole).unwrap();
    assert_eq!(assert_nothing_wrong(&cut_path, &written, "whole").len(), 3);
}

#[test]
fn any_flipped_head_field_skips_that_entry_and_keeps_its_neighbours() {
    let scratch = ScratchDirectory::new("icon_pack_flipped");
    let (path, written) = three_entry_pack(&scratch);
    let whole = std::fs::read(&path).unwrap();
    for (index, start) in head_starts(&written).into_iter().enumerate() {
        let damaged_key = written[index].0;
        let neighbours: BTreeSet<u64> = written.iter().map(|(key, ..)| *key).filter(|key| *key != damaged_key).collect();
        for field in HEAD_FIELDS {
            for flip in [1_u32, 0x100, 0x8000_0000, u32::MAX] {
                let mut damaged = whole.clone();
                for (byte, mask) in damaged[start + field..start + field + 4].iter_mut().zip(flip.to_le_bytes()) {
                    *byte ^= mask;
                }
                std::fs::write(&path, &damaged).unwrap();
                let case = format!("entry {index}, field {field}, flip {flip:x}");
                assert_eq!(assert_nothing_wrong(&path, &written, &case), neighbours, "{case}");
                let (pack, _) = read_all(&path);
                assert_eq!((pack.entry_count(), pack.facts(damaged_key)), (2, None), "{case}");
            }
        }
    }
}

#[test]
fn an_absurd_pixel_box_is_refused_without_reading_its_pixels() {
    let scratch = ScratchDirectory::new("icon_pack_huge");
    let (path, written) = three_entry_pack(&scratch);
    let whole = std::fs::read(&path).unwrap();
    let start = HEADER_BYTES as usize;
    // Sealed with a good checksum, so only the size check refuses it; the
    // length is the one written, so only that entry goes.
    let mut huge_box = whole.clone();
    rewrite_field(&mut huge_box, start, PIXELS_AT, &u32::MAX.to_le_bytes());
    std::fs::write(&path, &huge_box).unwrap();
    assert_eq!(assert_nothing_wrong(&path, &written, "huge box"), BTreeSet::from([2, 3]));
    // A 5000-pixel square claiming its full length past the end of the file.
    let mut huge_square = whole[..start + HEAD_BYTES as usize].to_vec();
    huge_square[16..20].copy_from_slice(&1_u32.to_le_bytes());
    for (field, value) in [(PIXELS_AT, 5000_u32), (WIDTH_AT, 5000), (WIDTH_AT + 4, 5000), (LENGTH_AT, 100_000_000)] {
        rewrite_field(&mut huge_square, start, field, &value.to_le_bytes());
    }
    huge_square.extend_from_slice(&[0; 64]);
    std::fs::write(&path, &huge_square).unwrap();
    assert_eq!(read_all(&path).0.entry_count(), 0);
}

#[test]
fn a_key_written_twice_keeps_the_first_entry() {
    let scratch = ScratchDirectory::new("icon_pack_twice");
    let (path, written) = three_entry_pack(&scratch);
    let mut bytes = std::fs::read(&path).unwrap();
    let second = head_starts(&written)[1];
    rewrite_field(&mut bytes, second, 0, &1_u64.to_le_bytes());
    std::fs::write(&path, &bytes).unwrap();
    assert_eq!(assert_nothing_wrong(&path, &written, "twice"), BTreeSet::from([1, 3]));
    assert_eq!(read_all(&path).0.entry_count(), 2);
}

#[test]
fn a_changed_pixel_drops_only_its_own_entry() {
    let scratch = ScratchDirectory::new("icon_pack_content_hash");
    let (path, written) = three_entry_pack(&scratch);
    let mut damaged = std::fs::read(&path).unwrap();
    damaged[head_starts(&written)[1] + HEAD_BYTES as usize + 1] ^= 0x40;
    std::fs::write(&path, &damaged).unwrap();
    let (mut pack, pixels) = read_all(&path);
    assert_eq!(pixels.keys().copied().collect::<BTreeSet<u64>>(), BTreeSet::from([1, 3]));
    assert_eq!(pack.facts(2), None, "a picture that fails its hash is forgotten");
    assert!(pack.has_changes());
    pack.save(super::pack_tests::TODAY, ICON_PACK_CAP).expect("saved");
    assert_eq!(assert_nothing_wrong(&path, &written, "after the save"), BTreeSet::from([1, 3]));
}

#[test]
fn a_bad_header_reads_as_an_empty_pack() {
    let scratch = ScratchDirectory::new("icon_pack_header");
    let (path, _) = three_entry_pack(&scratch);
    let whole = std::fs::read(&path).unwrap();
    let damage: [(usize, &[u8]); 5] = [
        (0, b"HXIX"),
        (4, &2_u32.to_le_bytes()),
        (12, &7_u32.to_le_bytes()),
        (16, &4_000_u32.to_le_bytes()),
        (16, &u32::MAX.to_le_bytes()),
    ];
    for (at, bytes) in damage {
        let mut damaged = whole.clone();
        damaged[at..at + bytes.len()].copy_from_slice(bytes);
        std::fs::write(&path, &damaged).unwrap();
        assert_eq!(read_all(&path).0.entry_count(), 0, "damage at {at}");
    }
    std::fs::write(&path, b"").unwrap();
    assert_eq!(IconPack::load(path, super::pack_tests::ENVIRONMENT).entry_count(), 0);
}
