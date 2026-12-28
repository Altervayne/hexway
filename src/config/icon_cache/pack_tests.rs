//! The pack round trip on scratch folders: every kind written and read back,
//! pixels stored since the last save, sizes refused, the full recheck after
//! an environment change, and the per-icon full check days. The helpers here
//! serve the damage and save tests too.

use super::format::{HEAD_BYTES, HEADER_BYTES, head_checksum};
use super::{
    CachedKind, CachedPixels, FULL_CHECK_DAYS, ICON_PACK_CAP, IconFacts, IconPack, NewIcon, PackEnvironment,
    content_hash,
};
use crate::config::scratch::ScratchDirectory;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(super) const TODAY: u32 = 20_412;

pub(super) const ENVIRONMENT: PackEnvironment = PackEnvironment { os_build: 26_200, light_theme: false };

/// What each key was written with: its facts and pixels, in file order.
pub(super) type Written = Vec<(u64, IconFacts, Vec<u8>)>;

pub(super) fn pixel_bytes(width: u32, height: u32, seed: u8) -> Vec<u8> {
    (0..width * height * 4).map(|index| (index as u8).wrapping_mul(seed) ^ seed).collect()
}

pub(super) fn icon(kind: CachedKind, (width, height): (u32, u32), seed: u8, day: u32) -> NewIcon {
    NewIcon {
        source_hash: u64::from(seed) << 32,
        kind,
        pixels: width.max(height),
        stamp: [u64::from(seed), u64::from(day)],
        width,
        height,
        bytes: Box::new(pixel_bytes(width, height, seed)),
        day,
    }
}

/// A saved pack at `path` of three small entries, keys 1 to 3, one of each
/// kind, drawn from `seeds`.
pub(super) fn pack_at(path: &Path, seeds: [u8; 3]) -> Written {
    let mut pack = IconPack::load(path.to_path_buf(), ENVIRONMENT);
    let shapes = [(CachedKind::App, (2, 2)), (CachedKind::Path, (3, 1)), (CachedKind::JumpLocation, (1, 2))];
    for (index, ((kind, size), seed)) in shapes.into_iter().zip(seeds).enumerate() {
        assert!(pack.store(index as u64 + 1, icon(kind, size, seed, TODAY)));
    }
    pack.save(TODAY, ICON_PACK_CAP).expect("saved");
    (1..=3)
        .zip(seeds)
        .map(|(key, seed)| {
            let facts = *pack.facts(key).expect("kept");
            (key, facts, pixel_bytes(facts.width, facts.height, seed))
        })
        .collect()
}

pub(super) fn three_entry_pack(scratch: &ScratchDirectory) -> (PathBuf, Written) {
    let path = scratch.path.join("icons.bin");
    let written = pack_at(&path, [3, 5, 7]);
    (path, written)
}

/// Where each entry's head starts in the file.
pub(super) fn head_starts(written: &Written) -> Vec<usize> {
    let mut starts = vec![HEADER_BYTES as usize];
    for (_, _, bytes) in &written[..written.len() - 1] {
        starts.push(starts[starts.len() - 1] + HEAD_BYTES as usize + bytes.len());
    }
    starts
}

/// Write `value` into the head at `start`, at `field`, and seal the head
/// again with a matching checksum.
pub(super) fn rewrite_field(bytes: &mut [u8], start: usize, field: usize, value: &[u8]) {
    bytes[start + field..start + field + value.len()].copy_from_slice(value);
    let checked = HEAD_BYTES as usize - 4;
    let checksum = head_checksum(&bytes[start..start + checked]);
    bytes[start + checked..start + checked + 4].copy_from_slice(&checksum.to_le_bytes());
}

/// Every entry `path` reads as, with its pixels when they read back.
pub(super) fn read_all(path: &Path) -> (IconPack, HashMap<u64, CachedPixels>) {
    let mut pack = IconPack::load(path.to_path_buf(), ENVIRONMENT);
    let pixels = pack.read_pixels(&[1, 2, 3, 4]).into_iter().map(|read| (read.key, read)).collect();
    (pack, pixels)
}

#[test]
fn every_kind_round_trips_with_its_facts_and_pixels() {
    let scratch = ScratchDirectory::new("icon_pack_round_trip");
    let (path, written) = three_entry_pack(&scratch);
    let (pack, pixels) = read_all(&path);
    assert_eq!(pack.entry_count(), 3);
    assert!(!pack.full_recheck_due() && !pack.has_changes());
    for (key, facts, bytes) in &written {
        assert_eq!(pack.facts(*key), Some(facts));
        assert_eq!(facts.content_hash, content_hash(bytes));
        assert_eq!(pixels[key].bytes, *bytes);
    }
    let length = std::fs::metadata(&path).unwrap().len();
    let pixel_total: u64 = written.iter().map(|(_, _, bytes)| bytes.len() as u64).sum();
    assert_eq!(length, HEADER_BYTES + 3 * HEAD_BYTES + pixel_total, "the layout holds nothing else");
}

#[test]
fn pixels_stored_since_the_last_save_read_back_before_it_once_a_key() {
    let scratch = ScratchDirectory::new("icon_pack_pending");
    let mut pack = IconPack::load(scratch.path.join("icons.bin"), ENVIRONMENT);
    assert!(pack.store(9, icon(CachedKind::Path, (2, 3), 11, TODAY)));
    let read = pack.read_pixels(&[9, 10, 9]);
    assert_eq!(read, [CachedPixels { key: 9, width: 2, height: 3, bytes: pixel_bytes(2, 3, 11) }]);
}

#[test]
fn a_key_asked_twice_reads_once_from_the_file() {
    let scratch = ScratchDirectory::new("icon_pack_read_twice");
    let (path, _) = three_entry_pack(&scratch);
    let mut pack = IconPack::load(path, ENVIRONMENT);
    let keys: Vec<u64> = pack.read_pixels(&[2, 1, 2, 2, 1]).iter().map(|read| read.key).collect();
    assert_eq!(keys, [1, 2]);
}

#[test]
fn a_size_that_does_not_fit_its_box_is_never_stored() {
    let scratch = ScratchDirectory::new("icon_pack_refused");
    let mut pack = IconPack::load(scratch.path.join("icons.bin"), ENVIRONMENT);
    let mut short = icon(CachedKind::App, (2, 2), 3, TODAY);
    short.bytes = Box::new(vec![0; 15]);
    let mut too_wide = icon(CachedKind::App, (2, 2), 3, TODAY);
    too_wide.pixels = 1;
    let mut huge = icon(CachedKind::App, (1, 1), 3, TODAY);
    huge.pixels = u32::MAX;
    for refused in [short, too_wide, huge] {
        assert!(!pack.store(1, refused));
    }
    assert_eq!(pack.entry_count(), 0);
    assert!(!pack.has_changes());
}

#[test]
fn a_changed_build_or_theme_marks_a_full_recheck_and_a_save_leaves_it_due() {
    let scratch = ScratchDirectory::new("icon_pack_environment");
    let (path, _) = three_entry_pack(&scratch);
    for changed in [PackEnvironment { os_build: 26_201, ..ENVIRONMENT }, PackEnvironment { light_theme: true, ..ENVIRONMENT }] {
        let mut pack = IconPack::load(path.clone(), changed);
        assert!(pack.full_recheck_due());
        assert_eq!(pack.entry_count(), 3, "entries stay until each is checked");
        pack.touch(1, TODAY + 1);
        pack.save(TODAY + 1, ICON_PACK_CAP).expect("saved");
        assert!(IconPack::load(path.clone(), changed).full_recheck_due(), "a save keeps it due");
        assert!(!IconPack::load(path.clone(), ENVIRONMENT).full_recheck_due(), "the header still names the old environment");
    }
}

#[test]
fn each_icon_is_due_a_full_check_a_week_after_its_last_one() {
    let scratch = ScratchDirectory::new("icon_pack_full_check");
    let path = scratch.path.join("icons.bin");
    let mut pack = IconPack::load(path.clone(), ENVIRONMENT);
    let week_ago = TODAY - FULL_CHECK_DAYS;
    for (key, day) in [(1, week_ago), (2, week_ago + 1), (3, 0), (4, TODAY + 2)] {
        assert!(pack.store(key, icon(CachedKind::App, (1, 1), key as u8, day)));
    }
    pack.touch(3, TODAY);
    assert_eq!(pack.due_full_check(TODAY), [1, 3], "a day ahead of today is not due");
    pack.restamp(1, [8, 9], TODAY);
    assert_eq!(pack.facts(1).map(|facts| facts.full_check_day), Some(week_ago), "a new stamp is no full check");
    pack.mark_fully_checked(3, TODAY);
    pack.save(TODAY, ICON_PACK_CAP).expect("saved");
    let pack = IconPack::load(path, ENVIRONMENT);
    assert_eq!(pack.due_full_check(TODAY), [1]);
    assert_eq!(pack.facts(3).map(|facts| (facts.full_check_day, facts.last_used_day)), Some((TODAY, TODAY)));
    assert_eq!(pack.due_full_check(TODAY + FULL_CHECK_DAYS), [1, 2, 3]);
}

#[test]
fn a_pack_of_the_first_layout_is_thrown_away_whole() {
    let scratch = ScratchDirectory::new("icon_pack_first_layout");
    let (path, _) = three_entry_pack(&scratch);
    let mut bytes = std::fs::read(&path).expect("the pack");
    bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
    std::fs::write(&path, bytes).expect("written");
    assert!(read_all(&path).1.is_empty());
}
