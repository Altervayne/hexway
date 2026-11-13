//! The reader following files on scratch stores: a file at a new place is
//! reported once per place with the facts it was kept with, and the writer
//! writes exactly those; a move back and forth is written each time; a
//! write that never landed is written again once the store changes; a
//! capture moved and edited is followed, still reading as changed; a real
//! rename on the scratch volume is followed end to end.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::entries::{CaptureNote, CaptureWrite, entry_of_text};
use super::feed::FeedItem;
use super::file_probe::probe_file;
use super::reader::HistoryReader;
use super::reader_tests::{ID, NOW, SIGHTING, WRITER_HANDS, folders, new_id, reader, recording_probe, request, spool_file_entry};
use super::writer::{Writer, WriterCommand};
use crate::config::CaptureMode;
use crate::config::module_history::{
    EntryBody, EntryId, FileReference, FileSighting, FileState, HistoryEntry, SeenFile, read_history,
};
use crate::config::scratch::ScratchDirectory;

/// The size and write time `spool_file_entry` keeps.
const KEPT: SeenFile = SeenFile { size: 10, written: 20, file_id: Some(ID) };

fn found_at(path: &Path, seen: SeenFile) {
    SIGHTING.set(Some(FileSighting::Seen { at_path: None, by_id: Some((path.to_owned(), seen)) }));
}

fn moved_paths(reader: &mut HistoryReader, id: &EntryId) -> Vec<PathBuf> {
    reader.serve(&request(&[id])).moved.into_iter().map(|(_, file)| file.path).collect()
}

fn kept_file(folder: &Path, id: &EntryId) -> FileReference {
    let read = read_history(folder, NOW as i64).expect("read");
    match &read.entry(id).expect("there").body {
        EntryBody::Screenshot(shot) => shot.file.clone(),
        EntryBody::Recording(recording) => recording.file.clone(),
        _ => None,
    }
    .expect("a file")
}

fn file_of_feed(feed: &[FeedItem], id: &EntryId) -> FileReference {
    feed.iter()
        .find_map(|item| match item {
            FeedItem::Entry(HistoryEntry { id: kept, body: EntryBody::Screenshot(shot), .. }) if kept == id => shot.file.clone(),
            _ => None,
        })
        .expect("a screenshot with its file")
}

#[test]
fn a_move_is_reported_once_per_place_back_and_forth_and_again_after_a_lost_write() {
    let scratch = ScratchDirectory::new("module_history_reader_moved_once");
    let folders = folders(&scratch);
    let id = spool_file_entry(&folders, &scratch.path.join("Screenshot.png"), Some(ID));
    let (place_b, place_c) = (scratch.path.join("B").join("Screenshot.png"), scratch.path.join("C").join("Screenshot.png"));
    let mut reader = reader(&scratch, recording_probe);
    found_at(&place_b, KEPT);
    let first = reader.serve(&request(&[&id]));
    assert_eq!(first.states, [(id.clone(), FileState::Moved(place_b.clone()))]);
    let expected = FileReference { path: place_b.clone(), size: 10, written: 20, file_id: Some(ID), volume: None };
    assert_eq!(first.moved, [(id.clone(), expected)], "the kept facts at the new place");
    assert!(moved_paths(&mut reader, &id).is_empty(), "written once, not at every read");
    for place in [&place_c, &place_b, &place_c] {
        found_at(place, KEPT);
        assert_eq!(moved_paths(&mut reader, &id), std::slice::from_ref(place), "B, C, B, C: each move written");
    }
    // The last write never landed: the next change to the store has it sent again.
    Writer::new(folders, WRITER_HANDS).serve(WriterCommand::Add(entry_of_text(new_id(), NOW as i64, "Due", false).0, None));
    assert_eq!(moved_paths(&mut reader, &id), [place_c], "retried once the store changed");
    SIGHTING.set(None);
}

#[test]
fn the_writer_keeps_the_facts_it_is_handed_even_when_the_file_moved_on() {
    let scratch = ScratchDirectory::new("module_history_reader_moved_facts");
    let folders = folders(&scratch);
    let id = spool_file_entry(&folders, &scratch.path.join("Screenshot.png"), Some(ID));
    let mut reader = reader(&scratch, recording_probe);
    found_at(&scratch.path.join("B.png"), KEPT);
    let answer = reader.serve(&request(&[&id]));
    SIGHTING.set(None);
    // Nothing is at B by the time the writer runs: it writes what it was handed.
    let (_, file) = answer.moved.into_iter().next().expect("a move");
    Writer::new(folders.clone(), WRITER_HANDS).serve(WriterCommand::Moved(id.clone(), file.clone()));
    assert_eq!(kept_file(&folders.hexsnap, &id), file);
    assert_eq!((file.size, file.written), (10, 20), "never 0 for a file gone again");
}

#[test]
fn a_capture_moved_and_edited_is_followed_and_still_reads_changed() {
    let scratch = ScratchDirectory::new("module_history_reader_changed_path");
    let folders = folders(&scratch);
    let id = spool_file_entry(&folders, &scratch.path.join("Screenshot.png"), Some(ID));
    let now_at = scratch.path.join("Kept").join("Screenshot.png");
    let edited = SeenFile { size: 99, written: 77, ..KEPT };
    let mut reader = reader(&scratch, recording_probe);
    found_at(&now_at, edited);
    let answer = reader.serve(&request(&[&id]));
    assert_eq!(answer.states, [(id.clone(), FileState::Changed { now_at: Some(now_at.clone()) })]);
    let (_, file) = answer.moved.into_iter().next().expect("followed");
    Writer::new(folders.clone(), WRITER_HANDS).serve(WriterCommand::Moved(id.clone(), file));
    let kept = kept_file(&folders.hexsnap, &id);
    assert_eq!((kept.path.as_path(), kept.size, kept.written), (now_at.as_path(), 10, 20), "its path, the capture's facts");
    SIGHTING.set(Some(FileSighting::Seen { at_path: Some(edited), by_id: Some((now_at, edited)) }));
    let after = reader.serve(&request(&[&id]));
    assert_eq!(after.states, [(id, FileState::Changed { now_at: None })], "changed where it is now");
    assert!(after.moved.is_empty());
    SIGHTING.set(None);
}

#[test]
fn a_file_renamed_on_its_volume_is_followed_and_written_back() {
    let scratch = ScratchDirectory::new("module_history_reader_follow");
    let folders = folders(&scratch);
    let path = scratch.write("Screenshot.png", b"\x89PNG capture");
    let mut note = CaptureNote::new(new_id(), NOW as i64, CaptureMode::Region, (8, 8));
    let CaptureWrite::Add(shot, payload) = note.write(Some(&path), None) else { panic!("an add") };
    let id = shot.id.clone();
    let mut writer = Writer::new(folders.clone(), WRITER_HANDS);
    writer.serve(WriterCommand::Add(shot, payload));
    let mut reader = reader(&scratch, probe_file);
    let first = reader.serve(&request(&[&id]));
    assert_eq!(first.states, [(id.clone(), FileState::Present)]);
    let kept = file_of_feed(first.feed.as_deref().expect("listed"), &id);
    let Some(_) = kept.file_id else {
        eprintln!("the scratch volume keeps no file ids; nothing to follow");
        return;
    };
    std::fs::create_dir_all(scratch.path.join("Kept")).expect("made");
    let moved = scratch.path.join("Kept").join("Renamed.png");
    std::fs::rename(&path, &moved).expect("renamed");
    let answer = reader.serve(&request(&[&id]));
    let [(_, FileState::Moved(found))] = answer.states.as_slice() else { panic!("followed: {:?}", answer.states) };
    let canonical = |path: &Path| std::fs::canonicalize(path).expect("there");
    assert_eq!(canonical(found), canonical(&moved));
    let [(_, file)] = answer.moved.as_slice() else { panic!("one move") };
    writer.serve(WriterCommand::Moved(id.clone(), file.clone()));
    let after = reader.serve(&request(&[&id]));
    assert_eq!(after.states, [(id.clone(), FileState::Present)], "the entry points to its new place");
    assert!(after.moved.is_empty());
    assert_eq!(canonical(&file_of_feed(after.feed.as_deref().expect("the spool changed"), &id).path), canonical(&moved));
    std::fs::remove_file(&moved).expect("deleted");
    assert_eq!(reader.serve(&request(&[&id])).states, [(id, FileState::Missing)]);
}
