//! The history entry each birth point makes, built from what the capture,
//! the read, the recording or the measure came to, with no disk work: a file
//! is named here by its path alone, and the writer reads its size and write
//! time before the entry is written. A screenshot keeps its image only when
//! it was saved nowhere; text keeps its counts, and its full text only when
//! the person turned that on.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::Arc;

// -- Crate Imports --
use crate::config::module_history::{
    EntryBody, EntryId, FileReference, HistoryEntry, Measure, Payload, PayloadKind, Recording, Screenshot, Sound, TextRead,
};
use crate::config::{CaptureMode, HexsnapSettings, RulerMode};
use crate::screen_tools::Tracks;
use crate::ui::RecordEnd;

/// What a payload holds, handed to the writer without another copy.
pub(in crate::app) type NotePayload = (PayloadKind, Arc<[u8]>);

/// A screenshot's history from its capture to its chip: its id, when it was
/// taken, its mode and size, and whether its entry went to the writer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct CaptureNote {
    id: EntryId,
    created: i64,
    mode: CaptureMode,
    size: (u32, u32),
    /// Its entry was written: a later save only points it at the file.
    noted: bool,
}

/// What a capture's note asks of the writer.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::app) enum CaptureWrite {
    /// Its entry, with the image it keeps when it was saved nowhere.
    Add(HistoryEntry, Option<NotePayload>),
    /// It was saved after all, to this file.
    Saved(EntryId, PathBuf),
    Nothing,
}

impl CaptureNote {
    /// The note of a still `size` pixels taken at `created` in `mode`.
    pub(in crate::app) fn new(id: EntryId, created: i64, mode: CaptureMode, size: (u32, u32)) -> CaptureNote {
        CaptureNote { id, created, mode, size, noted: false }
    }

    /// The id its entry is written under.
    pub(in crate::app) fn id(&self) -> &EntryId {
        &self.id
    }

    /// What the writer is asked once the capture's clipboard and save have
    /// answered: its entry the first time, pointing at `saved` or keeping
    /// `png` (the same bytes, not a copy); after that, only a save that put
    /// it in a file. A capture that was neither saved nor encoded leaves
    /// nothing.
    pub(in crate::app) fn write(&mut self, saved: Option<&Path>, png: Option<&Arc<[u8]>>) -> CaptureWrite {
        let png = png.filter(|png| !png.is_empty());
        let write = match (self.noted, saved, png) {
            (true, Some(path), _) => CaptureWrite::Saved(self.id.clone(), path.to_owned()),
            (true, None, _) | (false, None, None) => CaptureWrite::Nothing,
            (false, saved, png) => {
                let payload = png.filter(|_| saved.is_none()).map(|png| (PayloadKind::Image, Arc::clone(png)));
                let shot = Screenshot {
                    mode: self.mode,
                    width: self.size.0,
                    height: self.size.1,
                    file: saved.map(file_named),
                    payload: payload.as_ref().map(|(_, bytes)| Payload::Kept { bytes: bytes.len() as u64 }),
                    edited: None,
                    thumb_rev: 0,
                };
                let entry = HistoryEntry { id: self.id.clone(), created: self.created, body: EntryBody::Screenshot(shot) };
                CaptureWrite::Add(entry, payload)
            }
        };
        self.noted |= matches!(write, CaptureWrite::Add(..));
        write
    }
}

/// The entry of `text` read from the screen, and its full text as a payload
/// when `keep_text` is on and it fits.
pub(in crate::app) fn entry_of_text(id: EntryId, created: i64, text: &str, keep_text: bool) -> (HistoryEntry, Option<NotePayload>) {
    let (read, kept) = TextRead::of(text, keep_text);
    let payload = kept.map(|kept| (PayloadKind::Text, Arc::<[u8]>::from(kept.as_bytes())));
    (HistoryEntry { id, created, body: EntryBody::Text(read) }, payload)
}

/// The note of `text` read from the screen under Hexsnap's `settings`: its
/// full text goes with it only when they keep read text.
pub(in crate::app) fn text_note(id: EntryId, created: i64, text: &str, settings: &HexsnapSettings) -> (HistoryEntry, Option<NotePayload>) {
    entry_of_text(id, created, text, settings.keep_text)
}

/// The entry of a recording that ended as `end`, its file at `path`: only a
/// saved one makes one. A partial left by a failed save is saved, and
/// noted, by the next start's recovery; a discarded one was not wanted.
pub(in crate::app) fn entry_of_recording(id: EntryId, created: i64, end: &RecordEnd, path: Option<&Path>) -> Option<HistoryEntry> {
    let (RecordEnd::Saved { length, sound, .. }, Some(path)) = (end, path) else {
        return None;
    };
    let recording = Recording {
        file: Some(file_named(path)),
        width: None,
        height: None,
        duration_ms: Some(u64::try_from(length.as_millis()).unwrap_or(u64::MAX)),
        sound: sound_of(*sound),
        recovered: false,
        edited: None,
        thumb_rev: 0,
    };
    Some(HistoryEntry { id, created, body: EntryBody::Recording(recording) })
}

/// The entry of a recording a crash cut short, saved at `path` at the next
/// start. Its length and sources are not read from the partial: it reads as
/// recovered, with no length and no sound named.
pub(in crate::app) fn entry_of_recovered(id: EntryId, created: i64, path: &Path) -> HistoryEntry {
    let recording = Recording {
        file: Some(file_named(path)),
        width: None,
        height: None,
        duration_ms: None,
        sound: Sound::None,
        recovered: true,
        edited: None,
        thumb_rev: 0,
    };
    HistoryEntry { id, created, body: EntryBody::Recording(recording) }
}

/// The entry of a measure `size` pixels across and down in `mode` that
/// copied `copied`.
pub(in crate::app) fn entry_of_measure(id: EntryId, created: i64, mode: RulerMode, size: (u32, u32), copied: &str) -> HistoryEntry {
    HistoryEntry { id, created, body: EntryBody::Measure(Measure::new(mode, size, copied)) }
}

/// A file named by its path; the writer fills in its size and write time.
fn file_named(path: &Path) -> FileReference {
    FileReference { path: path.to_owned(), size: 0, written: 0, file_id: None, volume: None }
}

/// The sources a recording's file holds, as its entry names them.
fn sound_of(tracks: Tracks) -> Sound {
    match (tracks.system_sound, tracks.microphone) {
        (true, true) => Sound::Both,
        (true, false) => Sound::System,
        (false, true) => Sound::Microphone,
        (false, false) => Sound::None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CaptureNote, CaptureWrite, entry_of_measure, entry_of_recording, entry_of_recovered, entry_of_text};
    use crate::config::module_history::{EntryBody, EntryId, HistoryEntry, Payload, PayloadKind, Recording, Sound};
    use crate::config::{CaptureMode, RulerMode};
    use crate::screen_tools::Tracks;
    use crate::ui::{RecordEnd, SavedAfter};
    use std::path::Path;
    use std::sync::Arc;
    use std::time::Duration;

    // 2026-11-09T14:52:04Z.
    const AT: i64 = 1_794_235_924;

    fn id(counter: u16) -> EntryId {
        EntryId::from_parts(AT, 0x1A2C, counter).expect("in range")
    }

    fn shot(entry: &HistoryEntry) -> &crate::config::module_history::Screenshot {
        let EntryBody::Screenshot(shot) = &entry.body else { panic!("a screenshot: {entry:?}") };
        shot
    }

    fn png(bytes: &[u8]) -> Arc<[u8]> {
        Arc::from(bytes)
    }

    #[test]
    fn a_saved_capture_points_to_its_file_and_keeps_no_image() {
        let mut note = CaptureNote::new(id(1), AT, CaptureMode::Region, (640, 360));
        let saved = Path::new(r"C:\Pictures\Screenshots\Screenshot 2026-11-09 145204.png");
        let CaptureWrite::Add(entry, payload) = note.write(Some(saved), Some(&png(b"png"))) else { panic!("an add") };
        assert_eq!((entry.id.clone(), entry.created, payload), (id(1), AT, None));
        let shot = shot(&entry);
        assert_eq!((shot.mode, shot.width, shot.height, shot.payload), (CaptureMode::Region, 640, 360, None));
        let file = shot.file.as_ref().expect("its file");
        assert_eq!((file.path.as_path(), file.size, file.written), (saved, 0, 0), "the writer reads its size and time");
        let again = note.write(Some(saved), Some(&png(b"png")));
        assert_eq!(again, CaptureWrite::Saved(id(1), saved.to_owned()), "never added twice");
        assert_eq!(note.write(None, Some(&png(b"png"))), CaptureWrite::Nothing);
    }

    #[test]
    fn a_capture_saved_nowhere_keeps_its_png_and_a_later_save_points_it_at_the_file() {
        let mut note = CaptureNote::new(id(2), AT, CaptureMode::Window, (800, 600));
        let held = png(b"\x89PNG-bytes");
        let CaptureWrite::Add(entry, Some((kind, bytes))) = note.write(None, Some(&held)) else { panic!("an add with its image") };
        assert_eq!(kind, PayloadKind::Image);
        assert!(Arc::ptr_eq(&bytes, &held), "the same bytes, never copied");
        assert_eq!((shot(&entry).file.clone(), shot(&entry).payload), (None, Some(Payload::Kept { bytes: 10 })));
        let chosen = Path::new(r"D:\Kept\Screenshot.png");
        assert_eq!(note.write(Some(chosen), None), CaptureWrite::Saved(id(2), chosen.to_owned()));
    }

    #[test]
    fn a_capture_neither_saved_nor_encoded_leaves_nothing() {
        let mut note = CaptureNote::new(id(3), AT, CaptureMode::Screen, (1920, 1080));
        assert_eq!(note.write(None, None), CaptureWrite::Nothing);
        assert_eq!(note.write(None, Some(&png(b""))), CaptureWrite::Nothing);
        assert!(matches!(note.write(Some(Path::new(r"C:\x.png")), None), CaptureWrite::Add(..)), "not yet noted: added");
    }

    #[test]
    fn text_keeps_its_counts_and_its_words_only_when_asked() {
        let (entry, payload) = entry_of_text(id(4), AT, "Total\r\n42", false);
        let EntryBody::Text(read) = entry.body else { panic!("text") };
        assert_eq!((read.characters, read.lines, read.text_kept, payload), (9, 2, false, None));
        let (entry, payload) = entry_of_text(id(5), AT, "Total\r\n42", true);
        assert!(matches!(entry.body, EntryBody::Text(read) if read.text_kept));
        let (kind, bytes) = payload.expect("kept");
        assert_eq!((kind, &*bytes), (PayloadKind::Text, &b"Total\r\n42"[..]));
    }

    #[test]
    fn only_a_saved_recording_makes_an_entry_with_its_length_and_the_sound_it_holds() {
        let file = Path::new(r"C:\Videos\Screen Recordings\Screen Recording.mp4");
        let saved = RecordEnd::Saved {
            length: Duration::from_millis(42_500),
            bytes: Some(5),
            after: SavedAfter::LowSpace,
            sound_lost: Tracks { microphone: true, system_sound: false },
            sound: Tracks { microphone: false, system_sound: true },
        };
        let entry = entry_of_recording(id(6), AT, &saved, Some(file)).expect("an entry");
        let EntryBody::Recording(Recording { file: Some(reference), duration_ms, sound, recovered, width, .. }) = entry.body else {
            panic!("a recording with its file")
        };
        assert_eq!((reference.path.as_path(), duration_ms, sound, recovered, width), (file, Some(42_500), Sound::System, false, None));
        let kept = Some("Screen Recording.hexsnap-partial".to_owned());
        let partial = Some(Path::new(r"C:\Videos\Screen Recording.hexsnap-partial"));
        for end in [RecordEnd::NotSaved { kept: kept.clone() }, RecordEnd::NotDiscarded { kept }, RecordEnd::Discarded, RecordEnd::NoFolder] {
            assert_eq!(entry_of_recording(id(7), AT, &end, partial), None, "{end:?}");
        }
        assert_eq!(entry_of_recording(id(8), AT, &saved, None), None, "no file, no entry");
    }

    #[test]
    fn a_recovered_recording_reads_as_recovered_with_no_length() {
        let file = Path::new(r"C:\Videos\Screen Recordings\Screen Recording (2).mp4");
        let EntryBody::Recording(recording) = entry_of_recovered(id(9), AT, file).body else { panic!("a recording") };
        assert!(recording.recovered && recording.duration_ms.is_none());
        assert_eq!(recording.file.map(|reference| reference.path), Some(file.to_owned()));
    }

    #[test]
    fn a_measure_keeps_its_mode_size_and_one_line_of_what_it_copied() {
        let entry = entry_of_measure(id(10), AT, RulerMode::Box, (300, 120), "  300 x 120 \nsecond");
        let EntryBody::Measure(measure) = &entry.body else { panic!("a measure") };
        assert_eq!((measure.mode, measure.width, measure.height, measure.copied.as_str()), (RulerMode::Box, 300, 120, "300 x 120"));
        assert_eq!(entry.kind().module(), crate::config::module_history::HistoryModule::Hexspan);
    }
}
