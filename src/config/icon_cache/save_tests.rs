//! Saving on scratch folders: eviction order and the cap, changes kept
//! through a save, leftover temporary files removed at load, and a save the
//! file system refuses leaving the old pack whole.

use super::eviction::{Candidate, UNUSED_DAYS, kept_keys};
use super::format::{HEAD_BYTES, HEADER_BYTES};
use super::pack_tests::{ENVIRONMENT, TODAY, icon, pack_at, three_entry_pack};
use super::{CachedKind, ICON_PACK_CAP, IconPack, PackNotSaved, PackSaved, day_number, icon_pack_path};
use crate::config::scratch::ScratchDirectory;
use std::os::windows::fs::OpenOptionsExt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// Lets others read the file but neither write nor delete it, as a scanner
// holding it open does.
const FILE_SHARE_READ: u32 = 1;

fn candidate(key: u64, last_used_day: u32) -> Candidate {
    Candidate { key, last_used_day, byte_length: 36 }
}

fn file_names(scratch: &ScratchDirectory) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(&scratch.path)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn entries_unused_for_thirty_days_go_whatever_the_room() {
    let candidates = vec![
        candidate(1, TODAY),
        candidate(2, TODAY - UNUSED_DAYS),
        candidate(3, TODAY - UNUSED_DAYS + 1),
        candidate(4, 0),
        // The clock moved back: a day ahead of today counts as today.
        candidate(5, TODAY + 3),
    ];
    assert_eq!(kept_keys(candidates, TODAY, u64::MAX), [1, 3, 5]);
}

#[test]
fn the_least_recently_used_go_until_the_file_fits_its_cap() {
    let entry = HEAD_BYTES + 36;
    let candidates = vec![candidate(1, TODAY - 5), candidate(2, TODAY), candidate(3, TODAY - 2), candidate(4, TODAY - 2)];
    let cap = |count: u64| HEADER_BYTES + count * entry;
    assert_eq!(kept_keys(candidates.clone(), TODAY, cap(4)), [1, 2, 3, 4]);
    assert_eq!(kept_keys(candidates.clone(), TODAY, cap(4) - 1), [2, 3, 4]);
    // A tie on the day goes by key.
    assert_eq!(kept_keys(candidates.clone(), TODAY, cap(2)), [2, 3]);
    assert_eq!(kept_keys(candidates.clone(), TODAY, cap(1)), [2]);
    assert!(kept_keys(candidates, TODAY, HEADER_BYTES).is_empty());
}

#[test]
fn a_save_keeps_the_most_recently_used_within_the_cap() {
    let scratch = ScratchDirectory::new("icon_pack_cap");
    let path = scratch.path.join("icons.bin");
    let mut pack = IconPack::load(path.clone(), ENVIRONMENT);
    for key in 1..=6_u64 {
        assert!(pack.store(key, icon(CachedKind::App, (4, 4), key as u8, TODAY - 10 + key as u32)));
    }
    let cap = HEADER_BYTES + 4 * (HEAD_BYTES + 64);
    assert_eq!(pack.save(TODAY, cap).expect("saved"), PackSaved { kept: 4, dropped: 2 });
    assert!(!pack.has_changes());
    assert_eq!(std::fs::metadata(&path).unwrap().len(), cap);
    let pack = IconPack::load(path, ENVIRONMENT);
    assert_eq!((pack.facts(1), pack.facts(2)), (None, None));
    assert!((3..=6).all(|key| pack.facts(key).is_some()));
}

#[test]
fn touches_stamps_and_new_entries_last_through_a_save() {
    let scratch = ScratchDirectory::new("icon_pack_changes");
    let (path, written) = three_entry_pack(&scratch);
    let mut pack = IconPack::load(path.clone(), ENVIRONMENT);
    pack.touch(1, TODAY + 2);
    pack.restamp(2, [40, 41], TODAY + 1);
    assert!(pack.store(4, icon(CachedKind::Path, (2, 2), 13, TODAY + 2)));
    pack.save(TODAY + 2, ICON_PACK_CAP).expect("saved");
    let mut pack = IconPack::load(path, ENVIRONMENT);
    assert_eq!(pack.facts(1).map(|facts| facts.last_used_day), Some(TODAY + 2));
    assert_eq!(pack.facts(2).map(|facts| (facts.stamp, facts.last_used_day)), Some(([40, 41], TODAY + 1)));
    assert!(pack.facts(3).is_some(), "an entry nothing touched stays");
    let read = pack.read_pixels(&[1, 2, 4]);
    assert_eq!(read.len(), 3);
    assert_eq!(read.iter().find(|pixels| pixels.key == 1).map(|pixels| &pixels.bytes), Some(&written[0].2));
}

#[test]
fn only_old_temporary_files_of_other_processes_are_removed_at_load() {
    let scratch = ScratchDirectory::new("icon_pack_temporaries");
    let own = format!("icons.{}.tmp", std::process::id());
    // No process of this test run has a pid this large.
    let (old_other, fresh_other) = ("icons.4294967290.tmp", "icons.4294967291.tmp");
    let an_hour_ago = SystemTime::now() - Duration::from_secs(3600);
    for name in [own.as_str(), old_other, fresh_other, "icons..tmp", "icons.x1.tmp", "other.tmp", "icons.bin.tmp"] {
        let path = scratch.write(name, b"left");
        if name != fresh_other {
            std::fs::File::options().write(true).open(&path).unwrap().set_modified(an_hour_ago).unwrap();
        }
    }
    let pack = IconPack::load(scratch.path.join("icons.bin"), ENVIRONMENT);
    assert_eq!(pack.entry_count(), 0);
    let mut expected = vec![fresh_other.to_owned(), own, "icons..tmp".into(), "icons.bin.tmp".into(), "icons.x1.tmp".into(), "other.tmp".into()];
    expected.sort();
    assert_eq!(file_names(&scratch), expected);
}

#[test]
fn a_pack_removed_while_running_saves_what_it_still_holds() {
    let scratch = ScratchDirectory::new("icon_pack_removed");
    let (path, _) = three_entry_pack(&scratch);
    let mut pack = IconPack::load(path.clone(), ENVIRONMENT);
    std::fs::remove_file(&path).unwrap();
    assert!(pack.store(4, icon(CachedKind::App, (2, 2), 17, TODAY)));
    assert_eq!(pack.save(TODAY, ICON_PACK_CAP).expect("saved"), PackSaved { kept: 1, dropped: 3 });
    let mut pack = IconPack::load(path, ENVIRONMENT);
    assert_eq!(pack.entry_count(), 1);
    assert_eq!(pack.read_pixels(&[4]).len(), 1);
}

#[test]
fn a_pack_replaced_under_its_index_carries_nothing_over() {
    let scratch = ScratchDirectory::new("icon_pack_stale_offsets");
    let (path, _) = three_entry_pack(&scratch);
    let mut pack = IconPack::load(path.clone(), ENVIRONMENT);
    // Same keys and sizes, so the same offsets, but other pixels.
    let other_path = scratch.path.join("other").join("icons.bin");
    std::fs::create_dir_all(other_path.parent().unwrap()).unwrap();
    pack_at(&other_path, [9, 11, 13]);
    std::fs::write(&path, std::fs::read(&other_path).unwrap()).unwrap();
    assert!(pack.store(4, icon(CachedKind::App, (2, 2), 17, TODAY)));
    assert_eq!(pack.save(TODAY, ICON_PACK_CAP).expect("saved"), PackSaved { kept: 1, dropped: 3 });
    let mut pack = IconPack::load(path, ENVIRONMENT);
    assert_eq!((pack.entry_count(), pack.facts(1)), (1, None));
    let read = pack.read_pixels(&[1, 2, 3, 4]);
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].bytes, super::pack_tests::pixel_bytes(2, 2, 17));
}

#[test]
fn a_refused_rename_keeps_the_old_pack_and_the_changes() {
    let scratch = ScratchDirectory::new("icon_pack_refused_rename");
    let (path, _) = three_entry_pack(&scratch);
    let before = std::fs::read(&path).unwrap();
    let mut pack = IconPack::load(path.clone(), ENVIRONMENT);
    assert!(pack.store(4, icon(CachedKind::App, (2, 2), 17, TODAY)));
    let held = std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&path).expect("held");
    match pack.save(TODAY, ICON_PACK_CAP) {
        Err(PackNotSaved::Refused(error)) => assert!(error.raw_os_error().is_some(), "{error}"),
        other => panic!("expected a refused rename, got {other:?}"),
    }
    drop(held);
    assert_eq!(std::fs::read(&path).unwrap(), before, "the old pack is untouched");
    assert_eq!(file_names(&scratch), ["icons.bin"], "no temporary file is left");
    assert!(pack.has_changes() && pack.entry_count() == 4);
    assert_eq!(pack.read_pixels(&[1, 4]).len(), 2, "old offsets still read the old file");
    assert_eq!(pack.save(TODAY, ICON_PACK_CAP).expect("saved").kept, 4);
    assert_eq!(IconPack::load(path, ENVIRONMENT).entry_count(), 4);
}

#[test]
fn a_pack_whose_folder_cannot_be_made_is_not_saved() {
    let scratch = ScratchDirectory::new("icon_pack_no_folder");
    let blocker = scratch.write("blocker", b"a file, not a folder");
    let mut pack = IconPack::load(blocker.join("icons.bin"), ENVIRONMENT);
    assert!(pack.store(1, icon(CachedKind::App, (1, 1), 3, TODAY)));
    match pack.save(TODAY, ICON_PACK_CAP) {
        Err(PackNotSaved::Unwritten(error)) => assert!(!error.to_string().is_empty()),
        other => panic!("expected an unwritten save, got {other:?}"),
    }
    assert!(pack.has_changes());
}

#[test]
fn days_count_from_1970_and_the_pack_lives_under_local_app_data() {
    assert_eq!(day_number(UNIX_EPOCH), 0);
    assert_eq!(day_number(UNIX_EPOCH + Duration::from_secs(86_400 * TODAY as u64 + 86_399)), TODAY);
    assert_eq!(day_number(UNIX_EPOCH - Duration::from_secs(1)), 0);
    let path = icon_pack_path().expect("LOCALAPPDATA is set");
    assert!(path.ends_with("Hexway\\icons.bin"));
    assert_eq!(ICON_PACK_CAP, 16 * 1024 * 1024);
}
