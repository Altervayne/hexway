//! The history reader on scratch stores with a fixed clock: a store is read
//! again only once a stat sees it changed, and one that cannot be read
//! keeps what it showed; only the files of the entries shown are looked
//! at, a share never; a colour with no time stays out; the clipboard-only
//! images' space is counted. The helpers here serve `reader_move_tests`
//! too.

// -- Std Imports --
use std::cell::RefCell;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::entries::{CaptureNote, CaptureWrite, entry_of_measure, entry_of_recovered, entry_of_text};
use super::feed::{FeedItem, UNTIMED};
use super::file_probe::probe_file;
use super::reader::{HistoryReader, ReadRequest, ReadSources, ReaderHands};
use super::writer::{StoreFolders, Writer, WriterCommand, WriterHands};
use crate::config::module_history::{
    EntryBody, EntryId, FileId, FileReference, FileSighting, FileState, HistoryEntry, SeenFile, SpoolRecord, next_order,
    store_path, write_record,
};
use crate::config::scratch::ScratchDirectory;
use crate::config::{CaptureMode, HexColour, RulerMode};
use crate::platform::{DriveKind, drive_kind, rename_never_replacing};

// 2026-11-13T09:00:00Z.
pub(super) const NOW: u64 = 1_794_560_400;
pub(super) const ID: FileId = FileId { volume: 0x00C0_FFEE, id: [4; 16] };

fn fixed_clock() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(NOW)
}

pub(super) const WRITER_HANDS: WriterHands = WriterHands { clock: fixed_clock, rename: rename_never_replacing };

thread_local! {
    /// The paths the test probe was asked about, in order.
    static PROBED: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    /// What the test probe answers; the file as kept when unset.
    pub(super) static SIGHTING: RefCell<Option<FileSighting>> = const { RefCell::new(None) };
}

pub(super) fn recording_probe(file: &FileReference) -> FileSighting {
    PROBED.with_borrow_mut(|probed| probed.push(file.path.clone()));
    SIGHTING.with_borrow(Clone::clone).unwrap_or(FileSighting::Seen {
        at_path: Some(SeenFile { size: file.size, written: file.written, file_id: file.file_id }),
        by_id: None,
    })
}

pub(super) fn folders(scratch: &ScratchDirectory) -> StoreFolders {
    StoreFolders { hexsnap: scratch.path.join("Hexsnap").join("history"), hexspan: scratch.path.join("Hexspan").join("history") }
}

pub(super) fn reader(scratch: &ScratchDirectory, probe: fn(&FileReference) -> FileSighting) -> HistoryReader {
    let sources = ReadSources { stores: folders(scratch), colours: Some(scratch.path.join("Hexpick").join("history.ini")) };
    HistoryReader::new(sources, ReaderHands { clock: fixed_clock, probe })
}

pub(super) fn request(shown: &[&EntryId]) -> ReadRequest {
    ReadRequest { shown: shown.iter().map(|id| (*id).clone()).collect(), colour_size: 50 }
}

pub(super) fn new_id() -> EntryId {
    EntryId::allocate(NOW as i64).expect("in range")
}

/// A recording entry pointing at `path` as 10 bytes written at 20, written
/// straight to the spool.
pub(super) fn spool_file_entry(folders: &StoreFolders, path: &Path, file_id: Option<FileId>) -> EntryId {
    let mut entry = entry_of_recovered(new_id(), NOW as i64, path);
    if let EntryBody::Recording(recording) = &mut entry.body {
        recording.file = Some(FileReference { path: path.to_owned(), size: 10, written: 20, file_id, volume: None });
    }
    write_record(&folders.hexsnap, &SpoolRecord::add(&entry, next_order(NOW * 1000)), rename_never_replacing).expect("written");
    entry.id
}

fn copied_texts(feed: &[FeedItem]) -> Vec<String> {
    feed.iter()
        .filter_map(|item| match item {
            FeedItem::Entry(HistoryEntry { body: EntryBody::Measure(measure), .. }) => Some(measure.copied.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_store_is_read_again_only_once_a_stat_sees_it_changed() {
    let scratch = ScratchDirectory::new("module_history_reader_gate");
    let folders = folders(&scratch);
    let mut writer = Writer::new(folders.clone(), WRITER_HANDS);
    writer.serve(WriterCommand::Add(entry_of_measure(new_id(), NOW as i64, RulerMode::Box, (3, 4), "aaaa"), None));
    writer.serve(WriterCommand::Add(entry_of_text(new_id(), NOW as i64, "Total", false).0, None));
    writer.fold_waiting();
    let mut reader = reader(&scratch, recording_probe);
    let first = reader.serve(&request(&[])).feed.expect("the first read lists everything");
    assert_eq!(first.len(), 2);
    assert_eq!(reader.serve(&request(&[])).feed, None, "nothing changed: nothing sent");

    // Hexspan's store changed in place, with the same size and write time: no stat can tell.
    let span_store = store_path(&folders.hexspan);
    let written = std::fs::metadata(&span_store).and_then(|metadata| metadata.modified()).expect("there");
    let text = std::fs::read_to_string(&span_store).expect("read");
    std::fs::write(&span_store, text.replace("aaaa", "bbbb")).expect("written");
    File::options().write(true).open(&span_store).and_then(|file| file.set_modified(written)).expect("dated back");
    assert_eq!(reader.serve(&request(&[])).feed, None, "an unseen change is not read");

    // Hexsnap's spool takes a record: that store alone is read again.
    writer.serve(WriterCommand::Add(entry_of_text(new_id(), NOW as i64, "Due", false).0, None));
    let feed = reader.serve(&request(&[])).feed.expect("a spool record is a change");
    assert_eq!(feed.len(), 3);
    assert_eq!(copied_texts(&feed), ["aaaa"], "Hexspan's store was not read again");

    // A write that moves the write time is seen.
    File::options().write(true).open(&span_store).and_then(|file| file.set_modified(written + Duration::from_secs(5))).expect("dated");
    let feed = reader.serve(&request(&[])).feed.expect("its write time moved");
    assert_eq!(copied_texts(&feed), ["bbbb"]);
}

#[test]
fn a_store_that_cannot_be_read_keeps_what_it_showed_and_is_tried_again() {
    let scratch = ScratchDirectory::new("module_history_reader_unreadable");
    let folders = folders(&scratch);
    let mut writer = Writer::new(folders.clone(), WRITER_HANDS);
    writer.serve(WriterCommand::Add(entry_of_measure(new_id(), NOW as i64, RulerMode::Box, (3, 4), "aaaa"), None));
    writer.fold_waiting();
    let mut reader = reader(&scratch, recording_probe);
    assert_eq!(copied_texts(&reader.serve(&request(&[])).feed.expect("read")), ["aaaa"]);

    // A folder where the store was: it changed, and cannot be read.
    let store = store_path(&folders.hexspan);
    let kept = std::fs::read(&store).expect("read");
    std::fs::remove_file(&store).expect("removed");
    std::fs::create_dir(&store).expect("a folder in its place");
    for _ in 0..2 {
        let answer = reader.serve(&request(&[]));
        assert_eq!(answer.feed, None, "nothing new to list, nothing emptied");
    }
    std::fs::remove_dir(&store).expect("removed");
    std::fs::write(&store, String::from_utf8(kept).expect("text").replace("aaaa", "cccc")).expect("written");
    let feed = reader.serve(&request(&[])).feed.expect("read again once it reads");
    assert_eq!(copied_texts(&feed), ["cccc"]);
}

#[test]
fn only_the_files_of_the_entries_shown_are_looked_at() {
    let scratch = ScratchDirectory::new("module_history_reader_shown");
    let folders = folders(&scratch);
    let paths: Vec<PathBuf> = (0..3).map(|index| scratch.path.join(format!("recording {index}.mp4"))).collect();
    let ids: Vec<EntryId> = paths.iter().map(|path| spool_file_entry(&folders, path, None)).collect();
    let mut writer = Writer::new(folders.clone(), WRITER_HANDS);
    let text = entry_of_text(new_id(), NOW as i64, "Total", false).0;
    let text_id = text.id.clone();
    writer.serve(WriterCommand::Add(text, None));
    PROBED.with_borrow_mut(Vec::clear);
    let mut reader = reader(&scratch, recording_probe);
    let answer = reader.serve(&request(&[&ids[1], &text_id]));
    assert_eq!(PROBED.with_borrow(Clone::clone), [paths[1].clone()], "the one row on screen with a file");
    assert_eq!(answer.states, [(ids[1].clone(), FileState::Present)], "a text has no file state");
    assert_eq!(answer.feed.map(|feed| feed.len()), Some(4), "every entry is listed all the same");
}

#[test]
fn a_share_is_never_touched_and_a_drive_not_connected_says_so() {
    let share =
        FileReference { path: PathBuf::from(r"\\server\share\Screenshot.png"), size: 1, written: 1, file_id: Some(ID), volume: Some(7) };
    assert_eq!(probe_file(&share), FileSighting::Network);
    let unused = (b'D'..=b'Z').map(|letter| format!("{}:\\", letter as char)).find(|root| drive_kind(root) == DriveKind::Missing);
    let Some(root) = unused else {
        eprintln!("every drive letter is in use; no absent drive to look at");
        return;
    };
    let absent = FileReference { path: PathBuf::from(format!("{root}Screenshot.png")), ..share };
    assert_eq!(probe_file(&absent), FileSighting::DriveAbsent);
}

#[test]
fn colours_without_a_time_follow_the_list_untimed_and_the_kept_images_are_counted() {
    let scratch = ScratchDirectory::new("module_history_reader_colours");
    let folders = folders(&scratch);
    let picks = "[history]\ncolours = #111111, #222222\n\n[picked]\n222222 = 2026-11-13T08:59:00Z\n";
    std::fs::create_dir_all(scratch.path.join("Hexpick")).expect("made");
    std::fs::write(scratch.path.join("Hexpick").join("history.ini"), picks).expect("written");
    let mut note = CaptureNote::new(new_id(), NOW as i64, CaptureMode::Region, (8, 8));
    let png: Arc<[u8]> = Arc::from(&b"\x89PNG kept"[..]);
    let CaptureWrite::Add(shot, payload) = note.write(None, Some(&png)) else { panic!("an add") };
    Writer::new(folders, WRITER_HANDS).serve(WriterCommand::Add(shot, payload));
    let answer = reader(&scratch, recording_probe).serve(&request(&[]));
    let feed = answer.feed.expect("listed");
    let colour = HexColour::parse("#222222").expect("a colour");
    assert_eq!(feed.len(), 3);
    assert_eq!(feed[1], FeedItem::Colour { colour, picked: NOW as i64 - 60 }, "the timed colour, under the newer still");
    let untimed = HexColour::parse("#111111").expect("a colour");
    assert_eq!(feed[2], FeedItem::Colour { colour: untimed, picked: UNTIMED }, "the colour with no time, last, still listed");
    assert_eq!(answer.payload_bytes, png.len() as u64);
}
