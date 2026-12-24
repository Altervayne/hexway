//! The keeper over a scratch store: what is kept, counted, left out and
//! removed, and what reaches the disk when.

use super::history_keeper::{HistoryKeeper, Terms};
use super::keeper_index::{SAVE_DELAY, SAVE_RETRY};
use super::test_captures::{
    LIMITS, NOW, UNHURRIED, at, blobs, folder, heads, html, ingest, items, keeper, of, recording, rules, sourced, store,
    take, text, too_large, wide,
};
use crate::config::StoreCondition;
use crate::config::hexboard_test_store::{SECRET, files_with_the_secret};
use crate::config::scratch::ScratchDirectory;
use crate::hexboard::Kind;
use crate::platform::{ClipboardFormat, WatchRules};
use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

#[test]
fn copies_are_listed_newest_first_a_copy_made_again_moves_up_and_a_reload_gives_the_same() {
    let scratch = ScratchDirectory::new("keeper_lists");
    let folder = folder(&scratch);
    let mut writer = recording(&folder);
    let first = sourced(text("one"), "notes.exe");
    ingest(&mut writer, vec![first, text("https://a.example"), text("#F28C28")], LIMITS, at(NOW));
    take(&mut writer, text("one\r\n"), NOW + 5);
    assert_eq!(heads(&writer), ["one", "#F28C28", "https://a.example"]);
    let listed = items(&writer);
    assert_eq!(listed.iter().map(|item| item.kind).collect::<Vec<_>>(), [Kind::Text, Kind::Colour, Kind::Link]);
    assert_eq!((listed[0].copies, listed[0].copied, listed[0].used), (2, NOW, NOW + 5));
    assert_eq!((listed[0].source.as_deref(), listed[0].bytes), (Some("notes.exe"), 3));
    assert_eq!(writer.save_in(), Some(SAVE_DELAY));
    writer.save(NOW + 6);
    assert_eq!(writer.save_in(), None);
    assert_eq!(items(&writer), listed, "the write changes nothing");
    assert_eq!(blobs(&scratch), 3);
    drop(writer);
    let again = self::keeper(&folder);
    assert_eq!(items(&again), listed);
    assert_eq!(again.model().condition, StoreCondition::Read);
}

#[test]
fn opening_writes_nothing_and_nothing_is_kept_without_the_right_one_keeper_holds() {
    let scratch = ScratchDirectory::new("keeper_right");
    let folder = folder(&scratch);
    let mut first = keeper(&folder);
    take(&mut first, text("one"), NOW);
    first.save(NOW);
    assert!(items(&first).is_empty() && !scratch.path.join("Hexboard").exists());
    assert!(first.take_right(at(NOW)));
    let mut second = keeper(&folder);
    assert!(!second.take_right(at(NOW)));
    take(&mut second, text("two"), NOW);
    assert!(items(&second).is_empty() && !folder.exists());
    first.rest(at(NOW));
    assert!(second.take_right(at(NOW)), "given up while the first rests");
}

#[test]
fn a_capture_that_repeats_the_last_is_not_counted_until_a_rest_makes_it_new() {
    let scratch = ScratchDirectory::new("keeper_repeats");
    let mut keeper = recording(&folder(&scratch));
    for later in 0..3 {
        take(&mut keeper, text("one"), NOW + later);
    }
    let kept = items(&keeper);
    assert_eq!((kept[0].copies, kept[0].used, kept[0].copied), (1, NOW + 2, NOW), "used again, not copied again");
    keeper.rest(at(NOW));
    assert_eq!(keeper.save_in(), None, "what was owed is written");
    assert!(keeper.take_right(at(NOW)));
    take(&mut keeper, text("one"), NOW + 3);
    assert_eq!(items(&keeper)[0].copies, 2);
    take(&mut keeper, text("two"), NOW + 4);
    take(&mut keeper, text("one"), NOW + 5);
    assert_eq!((heads(&keeper), items(&keeper)[0].copies), (vec!["one".to_owned(), "two".to_owned()], 3));
}

#[test]
fn a_copy_whose_main_content_is_too_large_leaves_nothing_and_the_next_one_counts_whatever_it_holds() {
    let scratch = ScratchDirectory::new("keeper_too_large");
    let folder = folder(&scratch);
    let mut keeper = recording(&folder);
    take(&mut keeper, too_large(text("one"), ClipboardFormat::Png), NOW);
    let small = || Some(Arc::new(WatchRules { most_item_bytes: 2, ..WatchRules::clone(&rules()) }));
    keeper.ingest(vec![text("one")], &Terms { rules: &small, limits: LIMITS, at: at(NOW), hurry: &UNHURRIED });
    assert!(items(&keeper).is_empty() && keeper.save_in().is_none() && blobs(&scratch) == 0);
    take(&mut keeper, text("one"), NOW);
    assert_eq!(heads(&keeper), ["one"], "the same text, whole this time");
    ingest(&mut keeper, vec![too_large(text("two"), ClipboardFormat::Files), text("one")], LIMITS, at(NOW));
    assert_eq!(items(&keeper)[0].copies, 2, "another copy came between");
}

#[test]
fn a_text_whose_markup_alone_is_too_large_is_kept_as_plain_text() {
    let scratch = ScratchDirectory::new("keeper_markup_too_large");
    let mut keeper = recording(&folder(&scratch));
    let beside_an_image = of(&[(ClipboardFormat::Text, &wide("https://a.example")), (ClipboardFormat::Dib, b"no image")]);
    let cut = |capture, format| too_large(capture, format);
    let captures = vec![
        cut(text("one"), ClipboardFormat::Html),
        cut(cut(text("two"), ClipboardFormat::Html), ClipboardFormat::Rtf),
        cut(beside_an_image, ClipboardFormat::Html),
        cut(of(&[]), ClipboardFormat::Html),
    ];
    ingest(&mut keeper, captures, LIMITS, at(NOW));
    let kinds: Vec<Kind> = items(&keeper).iter().map(|item| item.kind).collect();
    assert_eq!(heads(&keeper), ["https://a.example", "two", "one"]);
    assert_eq!(kinds, [Kind::Link, Kind::Text, Kind::Text]);
    // Each fits alone, and both together do not.
    let markup = html("<b>three</b>");
    let most_item_bytes = markup.len();
    let tight = || Some(Arc::new(WatchRules { most_item_bytes, ..WatchRules::clone(&rules()) }));
    let rtf = vec![b'x'; most_item_bytes];
    let both =
        of(&[(ClipboardFormat::Text, &wide("three")), (ClipboardFormat::Html, &markup), (ClipboardFormat::Rtf, &rtf)]);
    keeper.ingest(vec![both], &Terms { rules: &tight, limits: LIMITS, at: at(NOW), hurry: &UNHURRIED });
    assert_eq!(items(&keeper)[0].head, "three");
    assert!(items(&keeper)[0].bytes <= most_item_bytes as u64);
}

#[test]
fn rules_that_change_while_a_batch_is_kept_reach_each_copy_before_it_is_read_and_before_it_is_written() {
    let scratch = ScratchDirectory::new("keeper_rules_change");
    let folder = folder(&scratch);
    let mut keeper = recording(&folder);
    let asked = Cell::new(0);
    // Asked three times for each copy: the pause comes before the second is
    // written.
    let paused = || {
        asked.set(asked.get() + 1);
        (asked.get() <= 4).then(rules)
    };
    let captures = vec![text("one"), text("two"), text("three")];
    keeper.ingest(captures, &Terms { rules: &paused, limits: LIMITS, at: at(NOW), hurry: &UNHURRIED });
    assert_eq!((heads(&keeper), blobs(&scratch)), (vec!["one".to_owned()], 1));
    let excluded = || Some(Arc::new(WatchRules { excluded: vec!["vault.exe".to_owned()], ..WatchRules::clone(&rules()) }));
    let captures = vec![text("four").made_by(r"C:\Vault\Vault.exe"), text("five")];
    keeper.ingest(captures, &Terms { rules: &excluded, limits: LIMITS, at: at(NOW), hurry: &UNHURRIED });
    assert_eq!(heads(&keeper), ["five", "one"]);
    let plain = || Some(Arc::new(WatchRules { keep_rich: false, ..WatchRules::clone(&rules()) }));
    let rich = of(&[(ClipboardFormat::Text, &wide("six")), (ClipboardFormat::Html, &html("<b>six</b>"))]);
    keeper.ingest(vec![rich], &Terms { rules: &plain, limits: LIMITS, at: at(NOW), hurry: &UNHURRIED });
    assert_eq!(items(&keeper)[0].kind, Kind::Text);
}

#[test]
fn a_pause_that_lands_while_a_copy_is_written_takes_its_file_away() {
    let scratch = ScratchDirectory::new("keeper_pause_mid_write");
    let folder = folder(&scratch);
    let mut keeper = recording(&folder);
    let asked = Cell::new(0);
    let paused = || {
        asked.set(asked.get() + 1);
        (asked.get() <= 2).then(rules)
    };
    keeper.ingest(vec![text("one")], &Terms { rules: &paused, limits: LIMITS, at: at(NOW), hurry: &UNHURRIED });
    assert_eq!((asked.get(), items(&keeper).len(), blobs(&scratch), keeper.save_in()), (3, 0, 0, None));
    assert!(store(&folder).load(NOW).entries.is_empty());
}

#[test]
fn a_copy_whose_file_cannot_be_written_is_not_kept_and_made_again_it_is() {
    let scratch = ScratchDirectory::new("keeper_write_fails");
    let folder = folder(&scratch);
    let mut keeper = recording(&folder);
    take(&mut keeper, text("one"), NOW);
    keeper.save(NOW);
    // A file in the place of the folder every file is first written in.
    let temporaries = folder.join("tmp");
    std::fs::remove_dir_all(&temporaries).unwrap();
    std::fs::write(&temporaries, b"").unwrap();
    take(&mut keeper, text("two"), NOW);
    assert_eq!((heads(&keeper), blobs(&scratch), keeper.save_in()), (vec!["one".to_owned()], 1, None));
    take(&mut keeper, text("one"), NOW + 1);
    keeper.save(NOW + 1);
    assert_eq!(keeper.save_in(), Some(SAVE_RETRY), "the index is owed");
    std::fs::remove_file(&temporaries).unwrap();
    take(&mut keeper, text("two"), NOW + 2);
    keeper.save(NOW + 2);
    let kept = store(&folder).load(NOW);
    let kept: Vec<_> = kept.entries.iter().map(|entry| (entry.item.head.as_str(), entry.item.copies)).collect();
    assert_eq!(kept, [("two", 1), ("one", 2)]);
}

#[test]
fn a_copy_a_crash_left_unlisted_is_listed_by_the_next_recorder_and_counted_when_made_again() {
    let scratch = ScratchDirectory::new("keeper_crash");
    let folder = folder(&scratch);
    let mut first = recording(&folder);
    take(&mut first, text("one"), NOW);
    first.save(NOW);
    take(&mut first, text("two"), NOW + 1);
    drop(first);
    let mut next = keeper(&folder);
    assert_eq!(heads(&next), ["one"], "it may be another's, about to be listed");
    assert!(next.take_right(at(NOW + 2)));
    assert_eq!(heads(&next), ["two", "one"], "in the answer that gives the right");
    take(&mut next, text("two"), NOW + 2);
    next.save(NOW + 2);
    assert_eq!((heads(&next), items(&next)[0].copies), (vec!["two".to_owned(), "one".to_owned()], 2));
    assert_eq!((next.model().condition, blobs(&scratch)), (StoreCondition::Read, 2));
}

#[test]
fn a_full_disk_keeps_nothing_and_a_copy_made_again_once_there_is_room_is_kept() {
    let scratch = ScratchDirectory::new("keeper_disk_full");
    let folder = folder(&scratch);
    let mut keeper = HistoryKeeper::open(folder.clone(), store(&folder), |_| Some((256 << 20) + 2), at(NOW));
    assert!(keeper.take_right(at(NOW)));
    take(&mut keeper, text("one"), NOW);
    assert!(items(&keeper).is_empty() && !folder.exists());
    take(&mut keeper, text("1"), NOW);
    assert_eq!(heads(&keeper), ["1"], "it fits beside the reserve");
}

#[test]
fn a_hurried_keeper_writes_each_copy_at_once() {
    let scratch = ScratchDirectory::new("keeper_hurry");
    let folder = folder(&scratch);
    let mut keeper = recording(&folder);
    take(&mut keeper, text("one"), NOW);
    assert!(store(&folder).load(NOW).entries.is_empty(), "the index waits");
    let rules = || Some(rules());
    let hurry = AtomicBool::new(true);
    keeper.ingest(vec![text("two")], &Terms { rules: &rules, limits: LIMITS, at: at(NOW), hurry: &hurry });
    assert_eq!(keeper.save_in(), None);
    assert_eq!(store(&folder).load(NOW).entries.len(), 2);
}

#[test]
fn an_index_another_process_holds_is_written_later_and_nothing_is_lost() {
    let scratch = ScratchDirectory::new("keeper_locked");
    let folder = folder(&scratch);
    let mut keeper = recording(&folder);
    take(&mut keeper, text("one"), NOW);
    let lock = scratch.path.join("Hexboard").join("store.lock");
    let held = OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(lock).expect("opens");
    keeper.save(NOW);
    assert_eq!(keeper.save_in(), Some(SAVE_RETRY));
    take(&mut keeper, text("two"), NOW);
    assert_eq!(heads(&keeper), ["one"], "a copy whose file cannot be written is not listed");
    drop(held);
    take(&mut keeper, text("two"), NOW);
    keeper.save(NOW);
    assert_eq!((heads(&keeper), keeper.save_in()), (vec!["two".to_owned(), "one".to_owned()], None));
}

#[test]
fn no_file_holds_or_names_anything_copied() {
    let scratch = ScratchDirectory::new("keeper_secret");
    let mut keeper = recording(&folder(&scratch));
    let markup = html(&format!("<b>{SECRET}</b>"));
    let rich = of(&[(ClipboardFormat::Text, &wide(SECRET)), (ClipboardFormat::Html, &markup)]);
    let source = format!("{SECRET}.exe");
    ingest(&mut keeper, vec![sourced(text(SECRET), &source), rich], LIMITS, at(NOW));
    keeper.save(NOW);
    assert_eq!((items(&keeper).len(), blobs(&scratch)), (2, 2));
    // The right to record holds its file open, and it could not be read.
    keeper.rest(at(NOW));
    assert_eq!(files_with_the_secret(&scratch.path), Vec::<String>::new());
    assert!(!format!("{:?}", keeper.model()).contains(SECRET));
}
