//! What an entry's thumbnail is made from, and the key its pixels are kept
//! under on the device, decided from the entry and its file's state alone.
//! An entry that points to a file shows what the history kept of it only
//! once its file was checked in this run and found the capture (present or
//! moved) or out of reach (a drive not connected, a share): before that it
//! shows as loading, since the file may have been edited while nothing
//! looked. A still shows its master (or, without one, its file while that
//! is still the capture); a changed still shows its file as it is now,
//! decoded afresh, never the master. A recording shows its master, made
//! from its file's first frame the first time the file is here; a changed
//! recording shows its file's first frame as it is now, kept nowhere. A
//! clipboard-only still shows its master or the image kept, and no picture
//! once the payload cap dropped it. A missing file shows no picture, nor
//! does text or a measure. A view opened for the first time in a run thus
//! needs a read with its on-screen entries before their thumbnails come.
//! The key is FNV-1a over a namespace of its own, the entry and the exact
//! device size, and says whether the pixels are the kept ones or the
//! file's as it is now, so a still that turns changed never draws the
//! pixels it was captured with, and whether the file could be read, so a
//! picture that failed while it was out of reach is asked again once it is
//! back.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use crate::config::module_history::{
    EntryBody, EntryId, FileState, HistoryEntry, HistoryModule, Payload, PayloadKind, master_path, payload_path,
};

/// The bytes every thumbnail key starts from, so no other image's key
/// meets one.
const KEY_NAMESPACE: &[u8] = b"modules-history-thumbnail";

/// Which recording facts the entry still lacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct FactsWanted {
    pub(in crate::app) size: bool,
    pub(in crate::app) duration: bool,
}

/// What becomes of an entry's thumbnail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum ThumbPlan {
    /// Made from this.
    Make(ThumbSource),
    /// Its file is not checked yet in this run: it shows as loading until
    /// a read with it on screen says what became of the file.
    AwaitCheck,
    /// No picture: its placeholder.
    Placeholder,
}

/// What a thumbnail is made from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum ThumbSource {
    /// A still's master; without one, `fallback`: the image the history
    /// kept, or the capture file while it is still the capture.
    Kept { master: PathBuf, fallback: Option<PathBuf> },
    /// A changed still's file as it is now.
    CurrentFile(PathBuf),
    /// A recording's master; without one, made from `file`'s first frame
    /// when the file is here, filling in the facts the entry lacks.
    Recording { master: PathBuf, file: Option<PathBuf>, facts: FactsWanted },
    /// A changed recording's file as it is now: its first frame, kept
    /// nowhere.
    CurrentRecording(PathBuf),
}

/// The key a thumbnail's pixels are kept under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct ThumbKey {
    pub(in crate::app) module: HistoryModule,
    pub(in crate::app) id: EntryId,
    pub(in crate::app) rev: u32,
    /// The device pixels of the box it is decoded for.
    pub(in crate::app) width: u32,
    pub(in crate::app) height: u32,
    /// Made from the file as it is now, not from what the history kept.
    pub(in crate::app) current: bool,
    /// The file may be read for it: a picture that would not come while
    /// the file was out of reach is asked again once the file is back.
    pub(in crate::app) reaches_file: bool,
}

impl ThumbSource {
    /// Whether it reads the file as it is now.
    pub(in crate::app) fn is_current(&self) -> bool {
        matches!(self, ThumbSource::CurrentFile(_) | ThumbSource::CurrentRecording(_))
    }

    /// Whether anything beside the master may be read for it.
    pub(in crate::app) fn reaches_file(&self) -> bool {
        match self {
            ThumbSource::Kept { fallback, .. } => fallback.is_some(),
            ThumbSource::Recording { file, .. } => file.is_some(),
            ThumbSource::CurrentFile(_) | ThumbSource::CurrentRecording(_) => true,
        }
    }
}

impl ThumbKey {
    /// The key of `entry`'s thumbnail made from `source` for a box of
    /// `width` by `height` device pixels.
    pub(in crate::app) fn of(entry: &HistoryEntry, source: &ThumbSource, (width, height): (u32, u32)) -> ThumbKey {
        let rev = match &entry.body {
            EntryBody::Screenshot(shot) => shot.thumb_rev,
            EntryBody::Recording(recording) => recording.thumb_rev,
            EntryBody::Text(_) | EntryBody::Measure(_) => 0,
        };
        ThumbKey {
            module: entry.kind().module(),
            id: entry.id.clone(),
            rev,
            width,
            height,
            current: source.is_current(),
            reaches_file: source.reaches_file(),
        }
    }

    /// The device's key for it.
    pub(in crate::app) fn image_key(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut mix = |bytes: &[u8]| {
            for byte in bytes {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        mix(KEY_NAMESPACE);
        mix(self.module.name().as_bytes());
        mix(self.id.to_string().to_ascii_lowercase().as_bytes());
        mix(&self.rev.to_le_bytes());
        mix(&self.width.to_le_bytes());
        mix(&self.height.to_le_bytes());
        mix(&[u8::from(self.current), u8::from(self.reaches_file)]);
        hash
    }
}

/// What becomes of `entry`'s thumbnail, its store in `folder` and its file
/// in `state` (`None` before it was checked in this run).
pub(in crate::app) fn thumb_source(folder: &Path, entry: &HistoryEntry, state: Option<&FileState>) -> ThumbPlan {
    let (path, kept_master) = match &entry.body {
        EntryBody::Screenshot(shot) => match (&shot.file, shot.payload) {
            (Some(file), _) => (&file.path, master_path(folder, &entry.id, shot.thumb_rev)),
            (None, Some(Payload::Kept { .. })) => {
                let fallback = Some(payload_path(folder, &entry.id, PayloadKind::Image));
                return ThumbPlan::Make(ThumbSource::Kept { master: master_path(folder, &entry.id, shot.thumb_rev), fallback });
            }
            (None, Some(Payload::Dropped) | None) => return ThumbPlan::Placeholder,
        },
        EntryBody::Recording(recording) => match &recording.file {
            Some(file) => (&file.path, master_path(folder, &entry.id, recording.thumb_rev)),
            None => return ThumbPlan::Placeholder,
        },
        EntryBody::Text(_) | EntryBody::Measure(_) => return ThumbPlan::Placeholder,
    };
    let here = match state {
        None => return ThumbPlan::AwaitCheck,
        Some(FileState::Missing) => return ThumbPlan::Placeholder,
        Some(FileState::Changed { now_at }) => {
            let now_at = now_at.clone().unwrap_or_else(|| path.clone());
            return ThumbPlan::Make(match entry.body {
                EntryBody::Recording(_) => ThumbSource::CurrentRecording(now_at),
                _ => ThumbSource::CurrentFile(now_at),
            });
        }
        Some(FileState::Present) => Some(path.clone()),
        Some(FileState::Moved(moved)) => Some(moved.clone()),
        Some(FileState::DriveAbsent | FileState::NotChecked) => None,
    };
    ThumbPlan::Make(match &entry.body {
        EntryBody::Recording(recording) => ThumbSource::Recording {
            master: kept_master,
            file: here,
            facts: FactsWanted {
                size: recording.width.is_none() || recording.height.is_none(),
                duration: recording.duration_ms.is_none(),
            },
        },
        _ => ThumbSource::Kept { master: kept_master, fallback: here },
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FactsWanted, ThumbKey, ThumbPlan, ThumbSource, thumb_source};
    use crate::app::module_history::thumb_book::ThumbBook;
    use crate::app::module_history::entries::{CaptureNote, CaptureWrite, entry_of_measure, entry_of_recovered};
    use crate::config::module_history::{
        EntryBody, EntryId, FileState, HistoryEntry, HistoryModule, Payload, PayloadKind, master_path, payload_path,
    };
    use crate::config::{CaptureMode, RulerMode};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    const AT: i64 = 1_794_560_400;
    const FOLDER: &str = r"C:\Local\Hexsnap\history";

    fn id(counter: u16) -> EntryId {
        EntryId::from_parts(AT, 7, counter).expect("in range")
    }

    fn still(counter: u16, saved: Option<&Path>) -> HistoryEntry {
        let png: Arc<[u8]> = Arc::from(&b"\x89PNG"[..]);
        let mut note = CaptureNote::new(id(counter), AT, CaptureMode::Region, (1920, 1080));
        let CaptureWrite::Add(entry, _) = note.write(saved, Some(&png)) else { panic!("an add") };
        entry
    }

    fn key(counter: u16, rev: u32, size: (u32, u32), current: bool) -> ThumbKey {
        ThumbKey { module: HistoryModule::Hexsnap, id: id(counter), rev, width: size.0, height: size.1, current, reaches_file: true }
    }

    #[test]
    fn a_picture_that_failed_while_its_file_was_out_of_reach_is_asked_again_once_it_is_back() {
        let folder = Path::new(FOLDER);
        let entry = entry_of_recovered(id(5), AT, Path::new(r"E:\Videos\Screen Recording.mp4"));
        let key_in = |state: FileState| {
            let ThumbPlan::Make(source) = thumb_source(folder, &entry, Some(&state)) else { panic!("a picture") };
            ThumbKey::of(&entry, &source, (64, 40)).image_key()
        };
        let mut book = ThumbBook::default();
        let unplugged = key_in(FileState::DriveAbsent);
        assert!(book.ask(unplugged, false));
        assert!(book.answered(unplugged, book.epoch()));
        book.fail(unplugged);
        assert!(!book.ask(unplugged, false), "no master, no file: failed for the epoch");
        let back = key_in(FileState::Present);
        assert!(book.ask(back, false), "the disk is back: its first frame is asked for");
        assert_eq!(key_in(FileState::NotChecked), unplugged, "out of reach either way: one key");
    }

    #[test]
    fn the_key_changes_with_each_part_and_with_nothing_else() {
        let base = key(1, 0, (192, 120), false);
        assert_eq!(base.image_key(), key(1, 0, (192, 120), false).image_key(), "the same parts, the same key");
        let others = [
            key(2, 0, (192, 120), false),
            key(1, 1, (192, 120), false),
            key(1, 0, (193, 120), false),
            key(1, 0, (192, 121), false),
            key(1, 0, (120, 192), false),
            key(1, 0, (192, 120), true),
            ThumbKey { module: HistoryModule::Hexspan, ..base.clone() },
            ThumbKey { reaches_file: false, ..base.clone() },
        ];
        for other in &others {
            assert_ne!(other.image_key(), base.image_key(), "{other:?}");
        }
        let upper = EntryId::parse(&id(1).to_string().to_ascii_uppercase()).expect("an id");
        assert_eq!(ThumbKey { id: upper, ..base.clone() }.image_key(), base.image_key(), "an id in any case");
    }

    #[test]
    fn a_still_shows_its_master_its_kept_image_or_its_file_as_it_is_now() {
        let folder = Path::new(FOLDER);
        let master = master_path(folder, &id(1), 0);
        let clipboard_only = still(1, None);
        let payload = payload_path(folder, &id(1), PayloadKind::Image);
        let kept_image = ThumbPlan::Make(ThumbSource::Kept { master: master.clone(), fallback: Some(payload) });
        assert_eq!(thumb_source(folder, &clipboard_only, None), kept_image, "no file to check: shown at once");
        let mut dropped = clipboard_only.clone();
        if let EntryBody::Screenshot(shot) = &mut dropped.body {
            shot.payload = Some(Payload::Dropped);
        }
        assert_eq!(thumb_source(folder, &dropped, None), ThumbPlan::Placeholder, "Image no longer kept");

        let file = Path::new(r"D:\Pictures\Screenshot.png");
        let saved = still(1, Some(file));
        let plan = |state: Option<FileState>| thumb_source(folder, &saved, state.as_ref());
        let master_then = |fallback: Option<&Path>| ThumbPlan::Make(ThumbSource::Kept { master: master.clone(), fallback: fallback.map(Path::to_owned) });
        assert_eq!(plan(None), ThumbPlan::AwaitCheck, "not checked in this run: loading, never the master");
        assert_eq!(plan(Some(FileState::Present)), master_then(Some(file)));
        let moved = PathBuf::from(r"D:\Kept\Screenshot.png");
        assert_eq!(plan(Some(FileState::Moved(moved.clone()))), master_then(Some(&moved)));
        for quiet in [FileState::DriveAbsent, FileState::NotChecked] {
            assert_eq!(plan(Some(quiet.clone())), master_then(None), "{quiet:?}: the master, never the file");
        }
        let current = |path: &Path| ThumbPlan::Make(ThumbSource::CurrentFile(path.to_owned()));
        assert_eq!(plan(Some(FileState::Changed { now_at: None })), current(file), "never the old pixels");
        assert_eq!(plan(Some(FileState::Changed { now_at: Some(moved.clone()) })), current(&moved));
        assert_eq!(plan(Some(FileState::Missing)), ThumbPlan::Placeholder, "no picture");
    }

    #[test]
    fn a_recording_shows_its_master_made_once_from_its_file_while_the_file_is_here() {
        let folder = Path::new(FOLDER);
        let file = Path::new(r"D:\Videos\Screen Recording.mp4");
        let entry = entry_of_recovered(id(3), AT, file);
        let master = master_path(folder, &id(3), 0);
        let facts = FactsWanted { size: true, duration: true };
        let plan = |state: Option<FileState>| thumb_source(folder, &entry, state.as_ref());
        let made = |file: Option<&Path>| ThumbPlan::Make(ThumbSource::Recording { master: master.clone(), file: file.map(Path::to_owned), facts });
        assert_eq!(plan(Some(FileState::Present)), made(Some(file)));
        let moved = PathBuf::from(r"D:\Kept\Screen Recording.mp4");
        assert_eq!(plan(Some(FileState::Moved(moved.clone()))), made(Some(&moved)));
        assert_eq!(plan(Some(FileState::DriveAbsent)), made(None), "the master only, the file never opened");
        assert_eq!(plan(Some(FileState::NotChecked)), made(None));
        assert_eq!(plan(None), ThumbPlan::AwaitCheck, "loading until it is checked");
        assert_eq!(plan(Some(FileState::Changed { now_at: None })), ThumbPlan::Make(ThumbSource::CurrentRecording(file.to_owned())));
        assert_eq!(plan(Some(FileState::Missing)), ThumbPlan::Placeholder);
        let measure = entry_of_measure(id(4), AT, RulerMode::Box, (3, 4), "3 x 4");
        assert_eq!(thumb_source(folder, &measure, Some(&FileState::Present)), ThumbPlan::Placeholder, "no picture for a measure");
        let current = ThumbKey::of(&entry, &ThumbSource::CurrentRecording(file.to_owned()), (64, 40));
        assert!(current.current && current.rev == 0 && current.module == HistoryModule::Hexsnap);
    }

    #[test]
    fn a_raised_recording_revision_asks_for_a_new_thumbnail() {
        let folder = Path::new(FOLDER);
        let mut entry = entry_of_recovered(id(3), AT, Path::new(r"D:\Videos\Screen Recording.mp4"));
        let key_of = |entry: &HistoryEntry| {
            let ThumbPlan::Make(source) = thumb_source(folder, entry, Some(&FileState::Present)) else { panic!("a picture") };
            (ThumbKey::of(entry, &source, (64, 40)).image_key(), source)
        };
        let (first, _) = key_of(&entry);
        if let EntryBody::Recording(recording) = &mut entry.body {
            recording.thumb_rev = 1;
        }
        let (raised, source) = key_of(&entry);
        assert_ne!(first, raised, "a new key for the new revision");
        let ThumbSource::Recording { master, .. } = source else { panic!("a recording") };
        assert_eq!(master, master_path(folder, &id(3), 1), "its master is the raised revision's");
    }
}
