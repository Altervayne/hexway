//! The history writer on scratch folders with a fixed clock: what it is
//! handed lands in the spool and is folded at `FOLD_AT` and at its stop; a
//! write that fails is dropped and the next one lands; a payload that cannot
//! be written leaves the entry without it; a store the fold may not touch is
//! left alone until it changes; and a stop is bounded however much waits.

// -- Std Imports --
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::entries::{CaptureNote, CaptureWrite, entry_of_measure, entry_of_recording, entry_of_recovered, entry_of_text};
use super::file_facts::without_payload;
use super::store_watch::StoreWatch;
use super::writer::{ModuleHistoryWriter, StoreFolders, Writer, WriterCommand, WriterHands};
use crate::config::module_history::{
    EntryBody, EntryId, FOLD_AT, HistoryEntry, Payload, PayloadKind, Sound, read_history, spool_count, store_path,
};
use crate::config::scratch::ScratchDirectory;
use crate::config::{CaptureMode, RulerMode};
use crate::platform::rename_never_replacing;
use crate::screen_tools::Tracks;
use crate::ui::{RecordEnd, SavedAfter};

// 2026-11-13T09:00:00Z.
const NOW: u64 = 1_794_560_400;

fn fixed_clock() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(NOW)
}

const HANDS: WriterHands = WriterHands { clock: fixed_clock, rename: rename_never_replacing };

fn folders(scratch: &ScratchDirectory) -> StoreFolders {
    StoreFolders { hexsnap: scratch.path.join("Hexsnap").join("history"), hexspan: scratch.path.join("Hexspan").join("history") }
}

fn png(bytes: &[u8]) -> Arc<[u8]> {
    Arc::from(bytes)
}

fn new_id() -> EntryId {
    EntryId::allocate(NOW as i64).expect("in range")
}

fn measure() -> HistoryEntry {
    entry_of_measure(new_id(), NOW as i64, RulerMode::Line, (301, 1), "301")
}

fn store_text(folder: &Path) -> String {
    std::fs::read_to_string(store_path(folder)).unwrap_or_default()
}

/// Wait for `done`, looking every 20 ms; long enough that only a hang fails.
fn soon(mut done: impl FnMut() -> bool) -> bool {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(60) {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn every_entry_handed_over_is_folded_as_the_writer_stops() {
    let scratch = ScratchDirectory::new("module_history_writer_stop");
    let folders = folders(&scratch);
    let writer = ModuleHistoryWriter::spawn(folders.clone(), HANDS).expect("started");
    let mut note = CaptureNote::new(new_id(), NOW as i64, CaptureMode::Region, (64, 32));
    let CaptureWrite::Add(shot, payload) = note.write(None, Some(&png(b"\x89PNG kept"))) else { panic!("an add") };
    let shot_id = shot.id.clone();
    let (text, _) = entry_of_text(new_id(), NOW as i64, "Total\r\n42", false);
    let measure = measure();
    for command in [WriterCommand::Add(shot, payload), WriterCommand::Add(text.clone(), None), WriterCommand::Add(measure.clone(), None)] {
        assert!(writer.send(command));
    }
    writer.quit();
    let snap = store_text(&folders.hexsnap);
    assert!(snap.contains(&shot_id.section()) && snap.contains(&text.id.section()), "{snap}");
    assert!(snap.contains("payload_bytes = 9"), "{snap}");
    let image = crate::config::module_history::payload_path(&folders.hexsnap, &shot_id, PayloadKind::Image);
    assert_eq!(std::fs::read(image).expect("the image kept"), b"\x89PNG kept");
    assert!(store_text(&folders.hexspan).contains("copied = 301"));
    assert_eq!((spool_count(&folders.hexsnap), spool_count(&folders.hexspan)), (0, 0), "both spools folded");
}

#[test]
fn a_recording_and_a_recovered_one_are_folded_and_read_back_as_noted() {
    let scratch = ScratchDirectory::new("module_history_writer_recordings");
    let folders = folders(&scratch);
    let video = scratch.write("Screen Recording.mp4", b"a whole recording");
    let cut = scratch.write("Screen Recording (2).mp4", b"cut short");
    let saved = RecordEnd::Saved {
        length: Duration::from_millis(42_000),
        bytes: Some(17),
        after: SavedAfter::Asked,
        sound_lost: Tracks::default(),
        sound: Tracks { microphone: true, system_sound: true },
    };
    let ended = entry_of_recording(new_id(), NOW as i64, &saved, Some(&video)).expect("an entry");
    let recovered = entry_of_recovered(new_id(), NOW as i64, &cut);
    let writer = ModuleHistoryWriter::spawn(folders.clone(), HANDS).expect("started");
    for entry in [ended.clone(), recovered.clone()] {
        assert!(writer.send(WriterCommand::Add(entry, None)));
    }
    writer.quit();
    assert_eq!(spool_count(&folders.hexsnap), 0, "folded at the stop");
    let read = read_history(&folders.hexsnap, NOW as i64).expect("the store reads");
    let recording = |id: &EntryId| {
        let entry = read.entries.iter().find(|entry| entry.id == *id).expect("read back");
        let EntryBody::Recording(recording) = &entry.body else { panic!("a recording") };
        recording.clone()
    };
    let whole = recording(&ended.id);
    let file = whole.file.clone().expect("its file");
    assert_eq!((file.path, file.size, whole.duration_ms), (video, 17, Some(42_000)));
    assert_eq!((whole.sound, whole.recovered), (Sound::Both, false));
    let short = recording(&recovered.id);
    assert_eq!((short.duration_ms, short.recovered, short.file.map(|file| file.size)), (None, true, Some(9)));
}

#[test]
fn a_later_save_points_the_entry_at_its_file_and_its_image_goes() {
    let scratch = ScratchDirectory::new("module_history_writer_saved");
    let folders = folders(&scratch);
    let saved = scratch.path.join("Screenshot.png");
    std::fs::write(&saved, b"a saved png").expect("written");
    let mut note = CaptureNote::new(new_id(), NOW as i64, CaptureMode::Window, (8, 8));
    let CaptureWrite::Add(shot, payload) = note.write(None, Some(&png(b"png"))) else { panic!("an add") };
    let id = shot.id.clone();
    let writer = ModuleHistoryWriter::spawn(folders.clone(), HANDS).expect("started");
    assert!(writer.send(WriterCommand::Add(shot, payload)));
    let CaptureWrite::Saved(saved_id, path) = note.write(Some(&saved), None) else { panic!("an update") };
    assert!(writer.send(WriterCommand::Saved(saved_id, path)));
    writer.quit();
    let snap = store_text(&folders.hexsnap);
    assert!(snap.contains("size = 11") && !snap.contains("payload_bytes"), "{snap}");
    assert!(snap.contains(&format!("file = {}", saved.display())));
    let image = crate::config::module_history::payload_path(&folders.hexsnap, &id, PayloadKind::Image);
    assert!(!image.exists(), "the image it kept meanwhile is deleted by the fold");
}

#[test]
fn an_edited_image_lands_after_the_entry_it_replaces_the_image_of() {
    let scratch = ScratchDirectory::new("module_history_writer_image");
    let folders = folders(&scratch);
    let mut note = CaptureNote::new(new_id(), NOW as i64, CaptureMode::Region, (8, 8));
    let CaptureWrite::Add(shot, payload) = note.write(None, Some(&png(b"raw"))) else { panic!("an add") };
    let (id, unkept) = (shot.id.clone(), new_id());
    let writer = ModuleHistoryWriter::spawn(folders.clone(), HANDS).expect("started");
    assert!(writer.send(WriterCommand::Add(shot, payload)));
    assert!(writer.send(WriterCommand::Image(id.clone(), png(b"edited"))), "handed over at once, behind the add");
    assert!(writer.send(WriterCommand::Image(unkept.clone(), png(b"edited"))));
    writer.quit();
    let image = |id: &EntryId| crate::config::module_history::payload_path(&folders.hexsnap, id, PayloadKind::Image);
    assert_eq!(std::fs::read(image(&id)).expect("the image kept"), b"edited", "the kept copy is never the raw one");
    assert!(!image(&unkept).exists(), "an entry that keeps no image is given none");
}

#[test]
fn the_spool_folds_once_it_holds_fold_at_records_and_not_before() {
    let scratch = ScratchDirectory::new("module_history_writer_fold_at");
    let folders = folders(&scratch);
    let writer = ModuleHistoryWriter::spawn(folders.clone(), HANDS).expect("started");
    for _ in 0..FOLD_AT - 1 {
        assert!(writer.send(WriterCommand::Add(measure(), None)));
    }
    assert!(soon(|| spool_count(&folders.hexspan) == FOLD_AT - 1), "every record written");
    std::thread::sleep(Duration::from_millis(100));
    assert!(!store_path(&folders.hexspan).exists(), "one short of the mark: not folded");
    assert!(writer.send(WriterCommand::Add(measure(), None)));
    assert!(soon(|| spool_count(&folders.hexspan) == 0), "folded while the writer runs");
    assert_eq!(store_text(&folders.hexspan).matches("[entry.").count(), FOLD_AT);
    writer.quit();
}

#[test]
fn a_failed_write_is_dropped_and_the_writer_goes_on() {
    let scratch = ScratchDirectory::new("module_history_writer_failed");
    let folders = folders(&scratch);
    // A file where Hexsnap's folder should be: nothing can be written there.
    std::fs::create_dir_all(folders.hexsnap.parent().expect("a parent")).expect("made");
    std::fs::write(&folders.hexsnap, b"in the way").expect("written");
    let writer = ModuleHistoryWriter::spawn(folders.clone(), HANDS).expect("started");
    let (text, _) = entry_of_text(new_id(), NOW as i64, "lost", false);
    assert!(writer.send(WriterCommand::Add(text, None)));
    let kept = measure();
    assert!(writer.send(WriterCommand::Add(kept.clone(), None)), "the queue outlives the failure");
    writer.quit();
    assert!(store_text(&folders.hexspan).contains(&kept.id.section()));
    assert_eq!(std::fs::read(&folders.hexsnap).expect("still there"), b"in the way");
}

#[test]
fn a_payload_that_cannot_be_written_leaves_its_entry_without_it() {
    let scratch = ScratchDirectory::new("module_history_writer_payload");
    let folders = folders(&scratch);
    std::fs::create_dir_all(&folders.hexsnap).expect("made");
    std::fs::write(folders.hexsnap.join("payloads"), b"in the way").expect("written");
    let mut writer = Writer::new(folders.clone(), HANDS);
    let mut note = CaptureNote::new(new_id(), NOW as i64, CaptureMode::Screen, (4, 4));
    let CaptureWrite::Add(shot, payload) = note.write(None, Some(&png(b"png"))) else { panic!("an add") };
    assert!(writer.serve(WriterCommand::Add(shot.clone(), payload)).is_some(), "the entry still lands");
    writer.fold_waiting();
    let snap = store_text(&folders.hexsnap);
    assert!(snap.contains(&shot.id.section()) && snap.contains("payload = dropped"), "{snap}");
    let (text, _) = entry_of_text(new_id(), NOW as i64, "kept", true);
    assert!(matches!(without_payload(text).body, EntryBody::Text(read) if !read.text_kept));
    let EntryBody::Screenshot(shot) = without_payload(shot).body else { panic!("a screenshot") };
    assert_eq!(shot.payload, Some(Payload::Dropped));
}

#[test]
fn a_store_a_newer_build_wrote_is_left_alone_and_adds_keep_landing() {
    let scratch = ScratchDirectory::new("module_history_writer_newer");
    let folders = folders(&scratch);
    std::fs::create_dir_all(&folders.hexspan).expect("made");
    let newer = "[history]\r\nschema = 9\r\n";
    std::fs::write(store_path(&folders.hexspan), newer).expect("written");
    let mut writer = Writer::new(folders.clone(), HANDS);
    for _ in 0..FOLD_AT + 2 {
        writer.serve(WriterCommand::Add(measure(), None));
        writer.fold_when_full(crate::config::module_history::HistoryModule::Hexspan);
    }
    writer.fold_waiting();
    assert_eq!(store_text(&folders.hexspan), newer, "never written over");
    assert_eq!(spool_count(&folders.hexspan), FOLD_AT + 2, "every add kept in the spool");
}

#[test]
fn a_refused_store_is_tried_again_only_once_its_size_or_write_time_changes() {
    let stamp = Some((120, Some(fixed_clock())));
    assert!(StoreWatch::default().may_fold(stamp), "never refused: tried");
    let mut refused = StoreWatch::refused(stamp);
    assert!(!refused.may_fold(stamp), "the same store: not tried");
    assert!(refused.may_fold(Some((121, Some(fixed_clock())))), "its size changed: tried");
    assert!(refused.may_fold(stamp), "and no longer held back");
    let changed_time = Some((120, Some(fixed_clock() + Duration::from_secs(1))));
    assert!(StoreWatch::refused(stamp).may_fold(changed_time), "its write time changed: tried");
    assert!(StoreWatch::refused(stamp).may_fold(None), "deleted: tried");
}

/// Set while a test holds every rename of `held_rename` back.
static RENAMES_HELD: AtomicBool = AtomicBool::new(false);

/// A rename held back while `RENAMES_HELD` is set, as a stalled drive would
/// hold the writer.
fn held_rename(from: &Path, to: &Path) -> std::io::Result<()> {
    while RENAMES_HELD.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(10));
    }
    rename_never_replacing(from, to)
}

#[test]
fn a_stop_is_bounded_however_many_records_still_wait() {
    let scratch = ScratchDirectory::new("module_history_writer_bounded");
    let folders = folders(&scratch);
    RENAMES_HELD.store(true, Ordering::SeqCst);
    let held = WriterHands { clock: fixed_clock, rename: held_rename };
    let writer = ModuleHistoryWriter::spawn(folders.clone(), held).expect("started");
    for _ in 0..10 {
        assert!(writer.send(WriterCommand::Add(measure(), None)));
    }
    // Stopped from a thread of its own: a stop that waited for the held writer
    // would never come back.
    let (back, came_back) = std::sync::mpsc::channel();
    std::thread::spawn(move || back.send(writer.stop_by(Instant::now() + Duration::from_millis(150))));
    assert_eq!(came_back.recv_timeout(Duration::from_secs(60)), Ok(false), "let go at the deadline, still held");
    assert_eq!(spool_count(&folders.hexspan), 0, "every record still waited when it was let go");
    // Let the detached writer finish before its folder goes.
    RENAMES_HELD.store(false, Ordering::SeqCst);
    let done = || spool_count(&folders.hexspan) == 0 && store_text(&folders.hexspan).matches("[entry.").count() == 10;
    assert!(soon(done), "once the drive answers, the detached writer still lands and folds them");
    std::thread::sleep(Duration::from_millis(100));
}
