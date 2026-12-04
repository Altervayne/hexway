//! What an export asks of its worker: where the person asked it to go, and
//! the request that follows from it for the recording being edited.

// -- Std Imports --
use std::path::{Component, Path, PathBuf};

// -- Crate Imports --
use super::super::edit_worker::Expected;
use super::export_worker::ExportRequest;
use super::history::RecordingFollow;
use super::output::OutputTo;
use super::player::PlayerRelease;
use crate::screen_tools::DocumentState;

/// Where the person asked the export to go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state::snap_editor) enum Wanted {
    /// Beside the recording, under a numbered name.
    Both,
    /// Over the recording.
    Replace,
    /// Where the Save dialog chose.
    SaveAs(PathBuf),
}

/// The drive `path` is on, as a line names it: `D:`.
pub(super) fn drive_of(path: &Path) -> String {
    match path.components().next() {
        Some(prefix @ Component::Prefix(_)) => prefix.as_os_str().to_string_lossy().into_owned(),
        _ => String::new(),
    }
}

/// What an export of `wanted` asks of the worker, for the recording `from.0`
/// (its edited stem `from.1`), still `known` as a file, with the entry that
/// follows a Replace and the player's release for a write over the
/// recording; none when the recording has no folder.
pub(super) fn request_of(
    wanted: &Wanted,
    from: (&Path, String),
    (known, entry, release): (Expected, Option<RecordingFollow>, Option<PlayerRelease>),
    (state, scale): (DocumentState, f32),
) -> Option<ExportRequest> {
    let (source, stem) = from;
    let (to, release, entry) = match wanted {
        Wanted::Both => (OutputTo::KeepBoth { folder: source.parent()?.to_path_buf(), stem }, None, None),
        Wanted::Replace => (OutputTo::Replace { target: source.to_path_buf(), expected: known }, release, entry),
        Wanted::SaveAs(target) => (OutputTo::SaveAs { target: target.clone() }, release, None),
    };
    Some(ExportRequest { source: source.to_path_buf(), to, state, scale, release, entry })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Wanted, drive_of, request_of};
    use crate::app::state::snap_editor::edit_worker::Expected;
    use crate::app::state::snap_editor::video::history::RecordingFollow;
    use crate::app::state::snap_editor::video::output::OutputTo;
    use crate::config::module_history::EntryId;
    use crate::screen_tools::{Document, DocumentState};
    use std::path::{Path, PathBuf};

    fn state() -> DocumentState {
        Document::new_video(640, 360, 2_000).expect("a video").state().clone()
    }

    #[test]
    fn each_place_asks_the_worker_for_its_own_output_and_only_a_replace_has_an_entry_to_follow() {
        let source = Path::new(r"D:\Videos\Clip.mp4");
        let follow = RecordingFollow { folder: PathBuf::from(r"D:\store"), id: EntryId::from_parts(1_794_560_400, 1, 1).expect("an id") };
        let ask = |wanted: &Wanted| request_of(wanted, (source, "Clip (edited)".to_owned()), (Expected::Missing, Some(follow.clone()), None), (state(), 1.0)).expect("a request");
        let both = ask(&Wanted::Both);
        assert_eq!(both.to, OutputTo::KeepBoth { folder: PathBuf::from(r"D:\Videos"), stem: "Clip (edited)".to_owned() });
        assert!(both.entry.is_none(), "Keep both leaves the recording's entry as it was");
        let replace = ask(&Wanted::Replace);
        assert_eq!(replace.to, OutputTo::Replace { target: source.to_path_buf(), expected: Expected::Missing });
        assert_eq!(replace.entry, Some(follow.clone()));
        let chosen = PathBuf::from(r"E:\Out\Chosen.mp4");
        let save_as = ask(&Wanted::SaveAs(chosen.clone()));
        assert_eq!((save_as.to, save_as.entry), (OutputTo::SaveAs { target: chosen }, None));
        let nowhere = request_of(&Wanted::Both, (Path::new(""), String::new()), (Expected::Missing, None, None), (state(), 1.0));
        assert!(nowhere.is_none(), "no folder to write beside");
    }

    #[test]
    fn the_drive_is_the_prefix_of_the_path_and_a_relative_path_has_none() {
        assert_eq!(drive_of(Path::new(r"D:\Videos\Clip.mp4")), "D:");
        assert_eq!(drive_of(Path::new("Clip.mp4")), "");
    }
}
