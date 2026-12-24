//! Where an edited recording's export goes once it is written. It is
//! written beside where it goes, under a partial name of its own, then takes
//! its place by a rename on the same volume. Keep both gives it the first
//! free numbered name beside the recording, never replacing a file. Replace
//! has the player let go of the recording and waits until it says so, then
//! swaps the export in only while the recording is still the file it was
//! known to be, its history entry following (`history`); a player that does
//! not let go in time refuses it. Save as puts it where the Save dialog
//! chose, which asked before replacing a file; Save as onto the recording
//! itself is a Replace (`export_request`). A cancel that comes before the
//! export takes its place stops it there. Any refusal, failure or cancel
//! takes the partial away and leaves every other file as it was. No export
//! starts while a recording runs or finishes: the recording holds the
//! encoder.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::super::AppState;
use super::super::edit_worker::{Expected, Mismatch, WriteFailure, drop_partial, swap};
use super::export_worker::{ExportRequest, Exported};
use super::history::replace_noted;
use super::player::{PlayerRelease, Released};
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::platform::{MoveRefused, ReplaceRefused, SaveKind, SaveWords, SystemEvent, pick_save_path, rename_keeping_others};
use crate::screen_tools::{EXPORT_PARTIAL_EXTENSION, FileKind, MAXIMUM_SUFFIX, numbered_name};

const EDITED_NAME: TemplateKey<1> = TemplateKey::new("hexsnap.editor_output_name", ["stem"]);
const SAVE_AS: TextKey = TextKey::new("hexsnap.editor_output_save_as");
const MP4_TYPE: TextKey = TextKey::new("hexsnap.video_output_type");
const WHY_NAMES: TextKey = TextKey::new("hexsnap.editor_output_why_names");
const WHY_IN_USE: TextKey = TextKey::new("hexsnap.editor_output_why_in_use");
const WHY_REFUSED: TextKey = TextKey::new("hexsnap.editor_output_why_refused");
const WHY_WRITE: TextKey = TextKey::new("hexsnap.editor_output_why_write");
const WHY_NO_FOLDER: TextKey = TextKey::new("hexsnap.video_why_no_folder");
const WHY_HELD: TextKey = TextKey::new("hexsnap.video_why_held");
const WHY_CHANGED: TextKey = TextKey::new("hexsnap.video_why_changed");
/// Why the Save dialog gave no place: another dialog is open, or it failed.
pub(in crate::app::state::snap_editor) const WHY_DIALOG_OPEN: TextKey = TextKey::new("hexsnap.editor_output_why_dialog_open");
pub(in crate::app::state::snap_editor) const WHY_DIALOG: TextKey = TextKey::new("hexsnap.editor_output_why_dialog");
/// Why no export starts while a recording runs.
pub(in crate::app::state::snap_editor) const WHY_RECORDING: TextKey = TextKey::new("hexsnap.video_why_recording");
/// Why an export the volume has no room for does not start.
pub(in crate::app::state::snap_editor) const WHY_NO_ROOM: TextKey = TextKey::new("hexsnap.video_why_room");

/// How long Replace waits for the player to let go of the recording.
const RELEASE_WAIT: Duration = Duration::from_secs(3);

/// What the Save dialog answered: the path chosen, none when cancelled, or
/// why it failed.
pub(in crate::app::state::snap_editor) type Picked = Result<Option<PathBuf>, String>;

/// Where an export goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state::snap_editor) enum OutputTo {
    /// A new file in `folder` named after `stem`, numbered when taken.
    KeepBoth { folder: PathBuf, stem: String },
    /// Over the recording at `target`, while it is still `expected`.
    Replace { target: PathBuf, expected: Expected },
    /// At `target`, chosen in the Save dialog.
    SaveAs { target: PathBuf },
}

/// Why an export was not put where it goes; its partial is gone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state::snap_editor) enum OutputFailure {
    /// The folder it goes in is gone.
    NoFolder,
    /// Every name up to the highest number is taken.
    NoName,
    /// The player did not let go of the recording in time.
    Held,
    /// The rename failed, with this Windows error.
    Move(u32),
    /// The swap was refused or failed.
    Write(WriteFailure),
}

impl OutputTo {
    /// The folder the export is written in, and the stem its partial is
    /// named after.
    fn beside(&self) -> Option<(&Path, String)> {
        match self {
            OutputTo::KeepBoth { folder, stem } => Some((folder.as_path(), stem.clone())),
            OutputTo::Replace { target, .. } | OutputTo::SaveAs { target } => {
                Some((target.parent()?, target.file_stem()?.to_string_lossy().into_owned()))
            }
        }
    }

    /// The first free partial name beside where the export goes.
    pub(in crate::app::state::snap_editor) fn partial(&self) -> Result<PathBuf, OutputFailure> {
        let (folder, stem) = self.beside().filter(|(folder, _)| folder.is_dir()).ok_or(OutputFailure::NoFolder)?;
        let mut names = (1..=MAXIMUM_SUFFIX).map(|number| folder.join(numbered_name(&stem, number, EXPORT_PARTIAL_EXTENSION)));
        names.find(|path| !path.exists()).ok_or(OutputFailure::NoName)
    }
}

impl OutputFailure {
    /// The reason a status line gives for it.
    pub(in crate::app::state::snap_editor) fn why(&self) -> TextKey {
        match self {
            OutputFailure::NoFolder | OutputFailure::Write(WriteFailure::Refused(Mismatch::NoFolder | Mismatch::NoFile)) => WHY_NO_FOLDER,
            OutputFailure::NoName => WHY_NAMES,
            OutputFailure::Held => WHY_HELD,
            OutputFailure::Write(WriteFailure::Refused(_)) => WHY_CHANGED,
            OutputFailure::Write(WriteFailure::Replace(ReplaceRefused::InUse)) => WHY_IN_USE,
            OutputFailure::Move(_) | OutputFailure::Write(WriteFailure::Replace(_)) => WHY_REFUSED,
            OutputFailure::Write(WriteFailure::NotEncoded(_) | WriteFailure::Save(_)) => WHY_WRITE,
        }
    }
}

/// Put the export `exported`, written to `partial`, where `request` sends
/// it: the path it is saved at, or none when `cancel` was set before it took
/// its place, the partial gone.
pub(super) fn finish(request: &ExportRequest, partial: &Path, exported: Exported, cancel: &AtomicBool) -> Result<Option<PathBuf>, OutputFailure> {
    let cancelled = || {
        let set = cancel.load(Ordering::Relaxed);
        if set {
            drop_partial(partial);
        }
        set
    };
    match &request.to {
        OutputTo::KeepBoth { .. } | OutputTo::SaveAs { .. } if cancelled() => Ok(None),
        OutputTo::KeepBoth { folder, stem } => keep_both(partial, folder, stem).map(Some),
        OutputTo::Replace { target, expected } => {
            let released = let_go(request.release.as_ref());
            if cancelled() {
                return Ok(None);
            }
            released.inspect_err(|_| drop_partial(partial))?;
            replace_noted(partial, target, *expected, exported, request.entry.as_ref()).map_err(OutputFailure::Write)?;
            Ok(Some(target.clone()))
        }
        OutputTo::SaveAs { target } => {
            swap(partial, target, None).map_err(OutputFailure::Write)?;
            Ok(Some(target.clone()))
        }
    }
}

/// Rename `partial` to the first free name after `stem` in `folder`.
pub(super) fn keep_both(partial: &Path, folder: &Path, stem: &str) -> Result<PathBuf, OutputFailure> {
    for number in 1..=MAXIMUM_SUFFIX {
        let path = folder.join(numbered_name(stem, number, FileKind::Recording.extension()));
        match rename_keeping_others(partial, &path) {
            Ok(()) => return Ok(path),
            Err(MoveRefused::NameTaken) => {}
            Err(MoveRefused::Failed(code)) => {
                drop_partial(partial);
                return Err(OutputFailure::Move(code));
            }
        }
    }
    drop_partial(partial);
    Err(OutputFailure::NoName)
}

/// Have the player let go of the recording before it is written over; a
/// player that does not in time refuses it. A player whose thread ended
/// without letting go holds nothing either: its reader went with the thread,
/// unwound by a panic or stopped, and a handle still open anywhere makes the
/// swap refuse rather than write over the recording.
fn let_go(release: Option<&PlayerRelease>) -> Result<(), OutputFailure> {
    match release.map_or(Released::LetGo, |release| release.release_by(Instant::now() + RELEASE_WAIT)) {
        Released::LetGo => Ok(()),
        Released::Gone => {
            eprintln!("hexway: the video player had stopped before the recording was replaced; nothing of it holds the file");
            Ok(())
        }
        Released::Held => {
            eprintln!("hexway: the video player did not let go of the recording in time, so it was not replaced");
            Err(OutputFailure::Held)
        }
    }
}

/// The Save dialog's words for an edit of the recording at `source`: it
/// opens in the recording's folder on the edited name.
pub(in crate::app::state::snap_editor) fn save_as_words(catalog: &Catalog, source: &Path) -> SaveWords {
    let stem = source.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    SaveWords {
        title: catalog.text(SAVE_AS).to_owned(),
        file_type: catalog.text(MP4_TYPE).to_owned(),
        file_name: format!("{}.{}", catalog.fill(EDITED_NAME, [stem.as_str()]), FileKind::Recording.extension()),
        kind: SaveKind::Mp4,
        folder: source.parent().map(Path::to_path_buf),
    }
}

impl AppState {
    /// Whether an export may not start now, and why: a recording counting
    /// down, running or finishing holds the encoder.
    pub(in crate::app::state::snap_editor) fn video_export_refused(&self) -> Option<TextKey> {
        (self.screen_tool.recording_runs() || self.screen_tool.records()).then_some(WHY_RECORDING)
    }

    /// The Save dialog over editor `editor`, outside the handler, for an
    /// edit of its recording; the answer lands in the editor's slot, with a
    /// wake of the work drain. Returns whether the dialog was asked for.
    pub(in crate::app::state::snap_editor) fn pick_video_path(&mut self, editor: u32) -> bool {
        let Some(instance) = self.snap_editors.open.iter().find(|instance| instance.serial == editor) else {
            return false;
        };
        let Some(video) = instance.video.as_ref().filter(|_| !self.runs.dialog_open.get()) else {
            return false;
        };
        let (owner, words, slot) = (instance.handle, save_as_words(self.catalog(), &video.path), Rc::clone(&video.picked));
        let (open, poster) = (Rc::clone(&self.runs.dialog_open), self.host.handle().worker_poster());
        open.set(true);
        let scheduled = self.host.handle().run_outside_handler(move || {
            let picked = pick_save_path(owner, &words).map_err(|error| error.to_string());
            open.set(false);
            *slot.borrow_mut() = Some(picked);
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        if let Err(error) = scheduled {
            self.runs.dialog_open.set(false);
            eprintln!("hexway: the Save dialog could not be shown: {error}");
            return false;
        }
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::super::edit_worker::{Expected, Mismatch, WriteFailure, look};
    use super::super::export_tests::{names, request};
    use super::super::export_worker::Exported;
    use super::super::player::Player;
    use super::{OutputFailure, OutputTo, WHY_NO_ROOM, WHY_RECORDING, finish, keep_both, save_as_words};
    use crate::config::scratch::ScratchDirectory;
    use crate::locale::Catalog;
    use crate::platform::{ReplaceRefused, SaveKind, WorkerPoster};
    use crate::screen_tools::Document;
    use std::path::Path;
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};

    const EXPORTED: Exported = Exported { duration_ms: 1_000, width: 640, height: 360, sound: false };

    fn document() -> Document {
        Document::new_video(640, 360, 2_000).expect("a video document")
    }

    /// No cancel asked.
    fn going() -> AtomicBool {
        AtomicBool::new(false)
    }

    #[test]
    fn the_partial_takes_the_first_free_name_beside_where_the_export_goes() {
        let scratch = ScratchDirectory::new("video_output_partial");
        let keep = OutputTo::KeepBoth { folder: scratch.path.clone(), stem: "Clip (edited)".to_owned() };
        assert_eq!(keep.partial(), Ok(scratch.path.join("Clip (edited).hexsnap-export")));
        scratch.write("Clip (edited).hexsnap-export", b"another export under way");
        assert_eq!(keep.partial(), Ok(scratch.path.join("Clip (edited) (2).hexsnap-export")), "never one under way");
        let replace = OutputTo::Replace { target: scratch.path.join("Clip.mp4"), expected: Expected::Missing };
        assert_eq!(replace.partial(), Ok(scratch.path.join("Clip.hexsnap-export")), "beside the recording it replaces");
        let gone = OutputTo::SaveAs { target: scratch.path.join("gone").join("Clip.mp4") };
        assert_eq!(gone.partial(), Err(OutputFailure::NoFolder));
    }

    #[test]
    fn keep_both_numbers_the_export_and_never_replaces_a_file() {
        let scratch = ScratchDirectory::new("video_output_keep_both");
        scratch.write("Clip.mp4", b"the recording");
        scratch.write("Clip (edited).mp4", b"an earlier edit");
        scratch.write("Clip (edited) (2).mp4", b"another");
        let partial = scratch.write("Clip (edited).hexsnap-export", b"the edit");
        let saved = keep_both(&partial, &scratch.path, "Clip (edited)").expect("kept");
        assert_eq!(saved, scratch.path.join("Clip (edited) (3).mp4"));
        assert_eq!(std::fs::read(&saved).expect("read"), b"the edit");
        assert_eq!(std::fs::read(scratch.path.join("Clip (edited).mp4")).expect("read"), b"an earlier edit");
        assert_eq!(names(&scratch.path), ["Clip (edited) (2).mp4", "Clip (edited) (3).mp4", "Clip (edited).mp4", "Clip.mp4"], "no partial");
        let missing = keep_both(&partial, &scratch.path, "Clip (edited)");
        assert!(matches!(missing, Err(OutputFailure::Move(_))), "{missing:?}");
    }

    #[test]
    fn replace_takes_the_recording_s_place_only_while_it_is_unchanged_and_save_as_over_a_chosen_file() {
        let scratch = ScratchDirectory::new("video_output_replace");
        let target = scratch.write("Clip.mp4", b"the recording");
        let source = scratch.path.join("Clip.mp4");
        let expected = look(&target);
        std::fs::write(&target, b"changed by another program").expect("written");
        let partial = scratch.write("Clip.hexsnap-export", b"the edit");
        let to = OutputTo::Replace { target: target.clone(), expected };
        let refused = finish(&request(&source, to, &document()), &partial, EXPORTED, &going());
        assert_eq!(refused, Err(OutputFailure::Write(WriteFailure::Refused(Mismatch::Changed))));
        assert_eq!(names(&scratch.path), ["Clip.mp4"], "the partial goes");
        assert_eq!(std::fs::read(&target).expect("read"), b"changed by another program");
        let partial = scratch.write("Clip.hexsnap-export", b"the edit");
        let to = OutputTo::Replace { target: target.clone(), expected: look(&target) };
        assert_eq!(finish(&request(&source, to, &document()), &partial, EXPORTED, &going()), Ok(Some(target.clone())));
        assert_eq!((std::fs::read(&target).expect("read"), names(&scratch.path)), (b"the edit".to_vec(), vec!["Clip.mp4".to_owned()]));
        let chosen = scratch.write("Chosen.mp4", b"a file the dialog asked to replace");
        let partial = scratch.write("Chosen.hexsnap-export", b"the edit again");
        let to = OutputTo::SaveAs { target: chosen.clone() };
        assert_eq!(finish(&request(&source, to, &document()), &partial, EXPORTED, &going()), Ok(Some(chosen.clone())));
        assert_eq!(std::fs::read(&chosen).expect("read"), b"the edit again");
    }

    #[test]
    fn replace_waits_for_the_player_to_let_go_and_a_held_recording_keeps_its_partial_away() {
        use std::os::windows::fs::OpenOptionsExt;
        let scratch = ScratchDirectory::new("video_output_release");
        let target = scratch.write("Clip.mp4", b"not a video the player can open");
        let player = Player::start(target.clone(), (64, 36), WorkerPoster::nowhere()).expect("a player");
        // Finding that the file cannot be played takes seconds on a busy machine.
        let opening = Instant::now();
        while player.state().failure.is_none() && opening.elapsed() < Duration::from_secs(60) {
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut asked = request(&target, OutputTo::Replace { target: target.clone(), expected: look(&target) }, &document());
        asked.release = Some(player.release_handle());
        let partial = scratch.write("Clip.hexsnap-export", b"the edit");
        assert_eq!(finish(&asked, &partial, EXPORTED, &going()), Ok(Some(target.clone())), "let go before the swap");
        drop(player);
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&target).expect("held");
        let partial = scratch.write("Clip.hexsnap-export", b"another edit");
        let to = OutputTo::Replace { target: target.clone(), expected: look(&target) };
        let failed = finish(&request(&target, to, &document()), &partial, EXPORTED, &going());
        drop(held);
        assert_eq!(failed, Err(OutputFailure::Write(WriteFailure::Replace(ReplaceRefused::InUse))));
        assert_eq!((std::fs::read(&target).expect("read"), names(&scratch.path)), (b"the edit".to_vec(), vec!["Clip.mp4".to_owned()]));
    }

    #[test]
    fn a_cancel_that_comes_before_the_swap_takes_the_partial_away_and_touches_nothing_else() {
        let scratch = ScratchDirectory::new("video_output_cancel");
        let target = scratch.write("Clip.mp4", b"the recording");
        let chosen = scratch.write("Chosen.mp4", b"a file the dialog asked to replace");
        let player = Player::start(target.clone(), (64, 36), WorkerPoster::nowhere()).expect("a player");
        let mut replace = request(&target, OutputTo::Replace { target: target.clone(), expected: look(&target) }, &document());
        replace.release = Some(player.release_handle());
        let keep = OutputTo::KeepBoth { folder: scratch.path.clone(), stem: "Clip (edited)".to_owned() };
        let save_as = OutputTo::SaveAs { target: chosen.clone() };
        for asked in [replace, request(&target, keep, &document()), request(&target, save_as, &document())] {
            let partial = scratch.write("Clip.hexsnap-export", b"the edit");
            assert_eq!(finish(&asked, &partial, EXPORTED, &AtomicBool::new(true)), Ok(None), "{:?}", asked.to);
            assert_eq!(names(&scratch.path), ["Chosen.mp4", "Clip.mp4"], "the partial goes and nothing is added");
        }
        assert_eq!(std::fs::read(&target).expect("read"), b"the recording");
        assert_eq!(std::fs::read(&chosen).expect("read"), b"a file the dialog asked to replace");
    }

    #[test]
    fn every_failure_has_a_reason_and_save_as_offers_the_edited_name_as_an_mp4() {
        let catalog = Catalog::english();
        let said = |failure: OutputFailure| catalog.text(failure.why()).to_owned();
        assert_eq!(said(OutputFailure::NoFolder), "the folder is gone");
        assert_eq!(said(OutputFailure::NoName), "every name is taken");
        assert_eq!(said(OutputFailure::Held), "the recording is still open");
        assert_eq!(said(OutputFailure::Move(5)), "Windows refused");
        assert_eq!(said(OutputFailure::Write(WriteFailure::Refused(Mismatch::Changed))), "the recording changed on disk");
        assert_eq!(said(OutputFailure::Write(WriteFailure::Refused(Mismatch::NoFolder))), "the folder is gone");
        assert_eq!(said(OutputFailure::Write(WriteFailure::Replace(ReplaceRefused::InUse))), "the file is in use or read-only");
        assert_eq!(said(OutputFailure::Write(WriteFailure::Replace(ReplaceRefused::NotAbsolute))), "Windows refused");
        assert_eq!(said(OutputFailure::Write(WriteFailure::NotEncoded(String::new()))), "the file could not be written");
        assert_eq!((catalog.text(WHY_RECORDING), catalog.text(WHY_NO_ROOM)), ("a recording is running", "the drive does not have room for it"));
        let words = save_as_words(catalog, Path::new(r"C:\Videos\Screen Recordings\Screen Recording 2026-12-04 101500.mp4"));
        assert_eq!(words.file_name, "Screen Recording 2026-12-04 101500 (edited).mp4");
        assert_eq!((words.kind, words.file_type.as_str(), words.title.as_str()), (SaveKind::Mp4, "MP4 video", "Save as"));
        assert_eq!(words.folder.as_deref(), Some(Path::new(r"C:\Videos\Screen Recordings")));
    }
}
