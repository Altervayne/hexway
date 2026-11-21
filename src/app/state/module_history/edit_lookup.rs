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
use crate::config::module_history::{EntryBody, EntryId, FileState, HistoryEntry, PayloadKind, payload_path};

/// What an Edit on a history entry reads.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::app::state) struct EditTarget {
    pub(in crate::app::state) id: EntryId,
    pub(in crate::app::state) path: PathBuf,
    /// Whether `path` is the capture's file, not the image the history kept.
    pub(in crate::app::state) saved: bool,
    pub(in crate::app::state) pixels: (u32, u32),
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
    use super::entry_target;
    use crate::config::CaptureMode;
    use crate::config::module_history::{EntryBody, EntryId, FileState, HistoryEntry, Payload, Screenshot};
    use std::path::PathBuf;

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
