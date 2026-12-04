//! The still a history row's Edit opens, or a chip's when the capture was not
//! saved: the entry behind a row's key or an id, and the file or kept image it
//! is read from now (`edit_source` holds the rules for each file state).

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::super::AppState;
use super::super::history_edit::{EditSource, edit_source};
use super::panel_rows::row_key;
use crate::app::module_history::FeedItem;
use crate::config::module_history::{EntryBody, EntryId, FileState, HistoryEntry, PayloadKind, Recording, payload_path};

/// What an Edit on a history entry reads.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::app::state) struct EditTarget {
    pub(in crate::app::state) id: EntryId,
    pub(in crate::app::state) path: PathBuf,
    /// Whether `path` is the capture's file, not the image the history kept.
    pub(in crate::app::state) saved: bool,
    pub(in crate::app::state) pixels: (u32, u32),
}

/// What an Edit on a recording's entry reads: the file, where it is now.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::app::state) struct VideoTarget {
    pub(in crate::app::state) id: EntryId,
    pub(in crate::app::state) path: PathBuf,
}

/// The file an Edit of `recording`, its file in `state` (`None` before it
/// was checked), reads now: a file changed in place is read as it is on disk;
/// none when the file is gone, on an absent drive or on a share, never probed.
pub(in crate::app::state) fn recording_source(recording: &Recording, state: Option<&FileState>) -> Option<PathBuf> {
    let file = recording.file.as_ref()?;
    match state {
        Some(FileState::Missing | FileState::DriveAbsent | FileState::NotChecked) => None,
        Some(FileState::Moved(path) | FileState::Changed { now_at: Some(path) }) => Some(path.clone()),
        Some(FileState::Present | FileState::Changed { now_at: None }) | None => Some(file.path.clone()),
    }
}

/// The target of `entry`, its file in `state`, when it can be edited;
/// `kept_in` gives the folder of the images its kind keeps.
fn entry_target(entry: &HistoryEntry, state: Option<&FileState>, kept_in: impl Fn() -> Option<PathBuf>) -> Option<EditTarget> {
    let EntryBody::Screenshot(shot) = &entry.body else {
        return None;
    };
    let (path, saved) = match edit_source(shot, state)? {
        EditSource::File(path) => (path, true),
        EditSource::Payload => (payload_path(&kept_in()?, &entry.id, PayloadKind::Image), false),
    };
    Some(EditTarget { id: entry.id.clone(), path, saved, pixels: (shot.width, shot.height) })
}

impl AppState {
    /// The still of the row under `key` and where it is read from, when it
    /// can be edited now.
    pub(in crate::app::state) fn history_edit_target(&self, key: u64) -> Option<EditTarget> {
        self.edit_target_where(|item| row_key(item) == key)
    }

    /// The still of the entry `id`, which the chip of a capture that was not
    /// saved edits: the image the history kept of it.
    pub(in crate::app::state) fn history_edit_target_of(&self, id: &EntryId) -> Option<EditTarget> {
        self.edit_target_where(|item| matches!(item, FeedItem::Entry(entry) if entry.id == *id))
    }

    /// The recording of the row under `key` and where it is read from, when
    /// it can be edited now.
    pub(in crate::app::state) fn history_video_target(&self, key: u64) -> Option<VideoTarget> {
        let FeedItem::Entry(entry) = self.module_history.known.feed()?.iter().find(|item| row_key(item) == key)? else {
            return None;
        };
        let EntryBody::Recording(recording) = &entry.body else {
            return None;
        };
        let path = recording_source(recording, self.module_history.known.state_of(&entry.id))?;
        Some(VideoTarget { id: entry.id.clone(), path })
    }

    fn edit_target_where(&self, wanted: impl Fn(&FeedItem) -> bool) -> Option<EditTarget> {
        let FeedItem::Entry(entry) = self.module_history.known.feed()?.iter().find(|item| wanted(item))? else {
            return None;
        };
        let kept_in = || self.module_history.folders.as_ref().map(|folders| folders.of(entry.kind().module()).to_path_buf());
        entry_target(entry, self.module_history.known.state_of(&entry.id), kept_in)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{entry_target, recording_source};
    use crate::config::CaptureMode;
    use crate::config::module_history::{
        EntryBody, EntryId, FileReference, FileState, HistoryEntry, Payload, Recording, Screenshot, Sound,
    };
    use std::path::PathBuf;

    fn recording(file: bool) -> Recording {
        let file = file.then(|| FileReference { path: PathBuf::from(r"C:\v.mp4"), size: 1, written: 1, file_id: None, volume: None });
        Recording { file, width: None, height: None, duration_ms: None, sound: Sound::None, recovered: false, edited: None, thumb_rev: 0 }
    }

    #[test]
    fn a_recording_is_edited_where_it_is_now_and_not_when_it_is_gone_on_an_absent_drive_or_never_probed() {
        let here = Some(PathBuf::from(r"C:\v.mp4"));
        let elsewhere = PathBuf::from(r"D:\w.mp4");
        let saved = recording(true);
        assert_eq!(recording_source(&saved, Some(&FileState::Present)), here);
        assert_eq!(recording_source(&saved, None), here, "not checked yet: the file is tried");
        assert_eq!(recording_source(&saved, Some(&FileState::Changed { now_at: None })), here, "changed in place: as it is on disk");
        assert_eq!(recording_source(&saved, Some(&FileState::Moved(elsewhere.clone()))), Some(elsewhere.clone()));
        assert_eq!(recording_source(&saved, Some(&FileState::Changed { now_at: Some(elsewhere.clone()) })), Some(elsewhere));
        for state in [FileState::Missing, FileState::DriveAbsent, FileState::NotChecked] {
            assert_eq!(recording_source(&saved, Some(&state)), None, "{state:?}");
        }
        assert_eq!(recording_source(&recording(false), Some(&FileState::Present)), None, "an entry with no file");
    }

    fn entry(file: bool, payload: Option<Payload>) -> HistoryEntry {
        let file = file.then(|| crate::config::module_history::FileReference { path: PathBuf::from(r"C:\a.png"), size: 1, written: 1, file_id: None, volume: None });
        let body = EntryBody::Screenshot(Screenshot { mode: CaptureMode::Region, width: 640, height: 480, file, payload, edited: None, thumb_rev: 0 });
        HistoryEntry { id: EntryId::from_parts(1_794_560_400, 5, 1).expect("in range"), created: 1_794_560_400, body }
    }

    #[test]
    fn a_capture_that_was_not_saved_edits_the_image_the_history_kept_and_one_with_nothing_kept_does_not() {
        let kept_in = || Some(PathBuf::from(r"C:\kept"));
        let kept = entry(false, Some(Payload::Kept { bytes: 9 }));
        let target = entry_target(&kept, None, kept_in).expect("a kept image edits");
        assert_eq!((target.saved, target.pixels, target.id.clone()), (false, (640, 480), kept.id.clone()));
        assert!(target.path.starts_with(r"C:\kept"), "{:?}", target.path);
        assert_eq!(entry_target(&entry(false, Some(Payload::Dropped)), None, kept_in), None);
        assert_eq!(entry_target(&kept, None, || None), None, "no folder for the images");
        let saved = entry_target(&entry(true, None), Some(&FileState::Present), || None).expect("a file");
        assert_eq!((saved.saved, saved.path), (true, PathBuf::from(r"C:\a.png")));
    }
}
