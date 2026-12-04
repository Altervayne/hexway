//! What an export asks of its worker: where the person asked it to go, and
//! the request that follows from it for the recording being edited. Save as
//! onto the recording itself, however its path is written, is a Replace: the
//! player lets go, the file must still be the one opened, and its history
//! entry follows.

// -- Std Imports --
use std::path::{Component, Path, PathBuf};

// -- Crate Imports --
use super::super::edit_worker::Expected;
use super::export_worker::ExportRequest;
use super::history::RecordingFollow;
use super::output::OutputTo;
use super::player::PlayerRelease;
use crate::app::install_folder::{resolved_folder, same_path_text};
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

impl Wanted {
    /// Where an export of the recording at `source` goes: Save as onto the
    /// recording itself is a Replace.
    pub(super) fn onto(self, source: &Path) -> Wanted {
        match self {
            Wanted::SaveAs(target) if is_same_file(&target, source) => Wanted::Replace,
            wanted => wanted,
        }
    }
}

/// Whether `first` and `second` name one file: the same path once the file
/// system resolves each, or as written when it cannot, in any case.
pub(super) fn is_same_file(first: &Path, second: &Path) -> bool {
    let resolved = |path: &Path| resolved_folder(path).unwrap_or_else(|| path.to_path_buf());
    same_path_text(&resolved(first), &resolved(second))
}

/// The drive `path` is on, as a line names it: `D:`.
pub(super) fn drive_of(path: &Path) -> String {
    match path.components().next() {
        Some(prefix @ Component::Prefix(_)) => prefix.as_os_str().to_string_lossy().into_owned(),
        _ => String::new(),
    }
}

/// What an export of `wanted`, already sent `onto` the recording, asks of
/// the worker, for the recording `from.0` (its edited stem `from.1`), still
/// `known` as a file, with the entry that follows a Replace and the player's
/// release for it; none when the recording has no folder.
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
        Wanted::SaveAs(target) => (OutputTo::SaveAs { target: target.clone() }, None, None),
    };
    Some(ExportRequest { source: source.to_path_buf(), to, state, scale, release, entry })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Wanted, drive_of, is_same_file, request_of};
    use crate::app::state::snap_editor::edit_worker::{Expected, look};
    use crate::app::state::snap_editor::video::history::RecordingFollow;
    use crate::app::state::snap_editor::video::output::OutputTo;
    use crate::config::module_history::EntryId;
    use crate::config::scratch::ScratchDirectory;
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
    fn save_as_onto_the_recording_itself_in_any_case_is_a_replace_with_its_check_and_its_entry() {
        let scratch = ScratchDirectory::new("video_request_onto_source");
        let source = scratch.write("Clip.mp4", b"the recording");
        let upper = PathBuf::from(source.to_string_lossy().to_uppercase());
        let dotted = scratch.path.join(".").join("clip.MP4");
        assert!(is_same_file(&upper, &source) && is_same_file(&dotted, &source), "{}", upper.display());
        assert!(!is_same_file(&scratch.path.join("Clip (edited).mp4"), &source), "a new name beside it");
        assert_eq!(Wanted::SaveAs(upper.clone()).onto(&source), Wanted::Replace);
        let elsewhere = scratch.path.join("Other.mp4");
        assert_eq!(Wanted::SaveAs(elsewhere.clone()).onto(&source), Wanted::SaveAs(elsewhere.clone()));
        assert_eq!(Wanted::Both.onto(&source), Wanted::Both);
        let follow = RecordingFollow { folder: scratch.path.join("history"), id: EntryId::from_parts(1_794_560_400, 1, 1).expect("an id") };
        let known = look(&source);
        let ask = |wanted: Wanted| request_of(&wanted.onto(&source), (&source, "Clip (edited)".to_owned()), (known, Some(follow.clone()), None), (state(), 1.0)).expect("a request");
        let onto = ask(Wanted::SaveAs(upper));
        assert_eq!(onto.to, OutputTo::Replace { target: source.clone(), expected: known }, "the file opened, checked before the swap");
        assert_eq!(onto.entry, Some(follow.clone()), "its entry follows");
        let other = ask(Wanted::SaveAs(elsewhere.clone()));
        assert_eq!((other.to, other.entry.is_none(), other.release.is_none()), (OutputTo::SaveAs { target: elsewhere }, true, true));
    }

    #[test]
    fn the_drive_is_the_prefix_of_the_path_and_a_relative_path_has_none() {
        assert_eq!(drive_of(Path::new(r"D:\Videos\Clip.mp4")), "D:");
        assert_eq!(drive_of(Path::new("Clip.mp4")), "");
    }
}
