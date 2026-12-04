//! What an export came to, said and acted on in the window that asked for
//! it. A file written beside the recording or where Save as chose gets a
//! history entry of its own and a line with Show in folder after it; one
//! written over the recording (Replace, or Save as onto it) leaves a document
//! that no longer describes the file, so the window closes. A cancel says
//! nothing. A failure says what it came to, with Retry after it unless the
//! drive has no room or the size needs an encoder this PC lacks: nothing was
//! written, and the player, let go of by a Replace or ended with a lost
//! device, starts again at the playhead.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::super::super::AppState;
use super::export_worker::{ExportFailure, ExportOutcome};
use super::history::kept_entry;
use super::output::WHY_NO_ROOM;
use crate::config::module_history::{EntryId, Sound};
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::platform::SystemCommand;
use crate::ui::copy::{VIDEO_EXPORT_FAILED, VIDEO_EXPORT_NO_SPACE, VIDEO_NEEDS_HARDWARE};
use crate::ui::{ExportAct, size_words};

const SAVED: TemplateKey<1> = TemplateKey::new("hexsnap.editor_output_saved", ["name"]);
/// "Not saved: " and a reason.
pub(super) const NOT_SAVED: TemplateKey<1> = TemplateKey::new("hexsnap.editor_output_not_saved", ["reason"]);

/// What the status bar says of an export.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// Written, under this file name.
    Saved(String),
    /// The drive had no room for this many bytes.
    NoSpace(u64),
    NeedsHardware,
    /// Not written, for this reason.
    NotSaved(TextKey),
    /// Not written, and no reason to give.
    Failed,
}

impl Line {
    /// The words in `catalog`, and whether they say a failure; `drive` is
    /// the drive that lacked room.
    pub(super) fn words(&self, catalog: &Catalog, drive: &str) -> (String, bool) {
        let said = |key: TextKey| (catalog.text(key).to_owned(), true);
        match self {
            Line::Saved(name) => (catalog.fill(SAVED, [name.as_str()]), false),
            Line::NoSpace(bytes) if !drive.is_empty() => (catalog.fill(VIDEO_EXPORT_NO_SPACE, [drive, size_words(*bytes, catalog).as_str()]), true),
            Line::NoSpace(_) => (catalog.fill(NOT_SAVED, [catalog.text(WHY_NO_ROOM)]), true),
            Line::NeedsHardware => said(VIDEO_NEEDS_HARDWARE),
            Line::NotSaved(why) => (catalog.fill(NOT_SAVED, [catalog.text(*why)]), true),
            Line::Failed => said(VIDEO_EXPORT_FAILED),
        }
    }
}

/// What an export's end does to its window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Landing {
    pub(super) line: Option<Line>,
    pub(super) tail: Option<ExportAct>,
    /// The file a history entry is noted for.
    pub(super) kept: Option<PathBuf>,
    /// The window closes: the export took the recording's place.
    pub(super) close: bool,
}

/// What `outcome` of an export of the recording at `source` does.
pub(super) fn landing(outcome: &ExportOutcome, source: &Path) -> Landing {
    let nothing = Landing { line: None, tail: None, kept: None, close: false };
    match outcome {
        ExportOutcome::Cancelled => nothing,
        ExportOutcome::Saved { path, .. } => {
            let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            let over = path == source;
            Landing { line: Some(Line::Saved(name)), tail: (!over).then_some(ExportAct::ShowInFolder), kept: (!over).then(|| path.clone()), close: over }
        }
        ExportOutcome::Failed(failure) => {
            let (line, retry) = match failure {
                ExportFailure::NoRoom(bytes) => (Line::NoSpace(*bytes), false),
                ExportFailure::NeedsHardware => (Line::NeedsHardware, false),
                ExportFailure::Output(failure) => (Line::NotSaved(failure.why()), true),
                ExportFailure::Video(_) | ExportFailure::Plates | ExportFailure::NothingKept | ExportFailure::Panicked => (Line::Failed, true),
            };
            Landing { line: Some(line), tail: retry.then_some(ExportAct::Retry), ..nothing }
        }
    }
}

impl AppState {
    /// Editor `serial`'s export ended with `ended.0`, writing to the drive
    /// `ended.1`: the window says so and acts on it.
    pub(super) fn land_video_export(&mut self, serial: u32, ended: (ExportOutcome, String)) {
        let (outcome, drive) = ended;
        let Some((source, history)) = self.video_of(serial).map(|video| (video.path.clone(), video.exports.history.clone())) else {
            return;
        };
        let landed = landing(&outcome, &source);
        let line = landed.line.as_ref().map(|line| line.words(self.catalog(), &drive));
        let sound = self.recording_sound(history.as_ref());
        let poster = self.host.handle().worker_poster();
        let Some(instance) = self.snap_editors.open.iter_mut().find(|editor| editor.serial == serial) else {
            return;
        };
        instance.view.end_export();
        instance.view.set_outcome(line);
        instance.view.set_export_tail(landed.tail);
        if matches!(outcome, ExportOutcome::Saved { .. }) {
            instance.document.mark_saved();
        }
        if landed.close {
            instance.handle.post_system_command(SystemCommand::Close);
        } else {
            let at = instance.view.playhead_ms().unwrap_or(0);
            if let Some(video) = instance.video.as_mut() {
                video.exports.saved.clone_from(&landed.kept);
                video.reopen(poster, at);
            }
            instance.follow_replace_offer();
        }
        instance.handle.invalidate_all();
        if let (Some(path), ExportOutcome::Saved { exported, .. }) = (landed.kept, &outcome)
            && let Some((id, created)) = self.history_id()
        {
            self.note_history(kept_entry(id, created, &path, *exported, sound), None);
        }
    }

    /// The recording of editor `serial`, while it is open.
    fn video_of(&self, serial: u32) -> Option<&super::editing::VideoEditing> {
        self.snap_editors.open.iter().find(|editor| editor.serial == serial)?.video.as_ref()
    }

    /// What the recording whose history entry is `id` was recorded with;
    /// the system's sound when it has none to say.
    fn recording_sound(&self, id: Option<&EntryId>) -> Sound {
        id.and_then(|id| self.recorded_with(id)).unwrap_or(Sound::System)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Line, landing};
    use crate::app::state::snap_editor::video::export_worker::{ExportFailure, ExportOutcome, Exported};
    use crate::app::state::snap_editor::video::output::{OutputFailure, WHY_NO_ROOM};
    use crate::locale::Catalog;
    use crate::ui::ExportAct;
    use std::path::PathBuf;

    const EXPORTED: Exported = Exported { duration_ms: 1_000, width: 640, height: 360, sound: true };

    fn saved(path: &str) -> ExportOutcome {
        ExportOutcome::Saved { path: PathBuf::from(path), exported: EXPORTED }
    }

    #[test]
    fn a_file_beside_the_recording_keeps_the_window_with_a_link_and_a_history_entry() {
        let source = PathBuf::from(r"D:\Videos\Clip.mp4");
        let landed = landing(&saved(r"D:\Videos\Clip (edited).mp4"), &source);
        assert_eq!(landed.line, Some(Line::Saved("Clip (edited).mp4".to_owned())));
        assert_eq!((landed.tail, landed.close), (Some(ExportAct::ShowInFolder), false));
        assert_eq!(landed.kept, Some(PathBuf::from(r"D:\Videos\Clip (edited).mp4")));
    }

    #[test]
    fn a_file_over_the_recording_closes_the_window_and_notes_no_new_entry() {
        let source = PathBuf::from(r"D:\Videos\Clip.mp4");
        let landed = landing(&saved(r"D:\Videos\Clip.mp4"), &source);
        assert_eq!((landed.close, landed.kept, landed.tail), (true, None, None));
        assert!(matches!(landed.line, Some(Line::Saved(_))));
    }

    #[test]
    fn a_cancel_says_nothing_and_a_failure_offers_retry_unless_retrying_cannot_help() {
        let source = PathBuf::from(r"D:\Videos\Clip.mp4");
        let failed = |failure: ExportFailure| landing(&ExportOutcome::Failed(failure), &source);
        let cancelled = landing(&ExportOutcome::Cancelled, &source);
        assert_eq!((cancelled.line, cancelled.tail, cancelled.kept, cancelled.close), (None, None, None, false));
        let broken = failed(ExportFailure::Plates);
        assert_eq!((broken.line, broken.tail), (Some(Line::Failed), Some(ExportAct::Retry)), "nothing written, Retry; a lost device ends the same way");
        let refused = failed(ExportFailure::Output(OutputFailure::Held));
        assert_eq!((refused.line.clone(), refused.tail), (Some(Line::NotSaved(OutputFailure::Held.why())), Some(ExportAct::Retry)));
        for failure in [ExportFailure::NoRoom(5 << 30), ExportFailure::NeedsHardware] {
            assert_eq!(failed(failure).tail, None);
        }
        assert!(failed(ExportFailure::Plates).kept.is_none() && !failed(ExportFailure::NothingKept).close);
    }

    #[test]
    fn the_lines_read_in_english_with_the_estimate_and_the_drive_and_fall_back_to_the_reason_without_one() {
        let catalog = Catalog::english();
        let words = |line: Line, drive: &str| line.words(catalog, drive);
        assert_eq!(words(Line::Saved("Clip (edited).mp4".to_owned()), ""), ("Saved as Clip (edited).mp4".to_owned(), false));
        assert_eq!(words(Line::NoSpace(1_288_490_189), "D:"), ("Not enough space on D: - about 1.2 GB needed.".to_owned(), true));
        let unnamed = words(Line::NoSpace(1_288_490_189), "");
        assert_eq!(unnamed, (format!("Not saved: {}", catalog.text(WHY_NO_ROOM)), true));
        assert_eq!(words(Line::Failed, ""), ("Export failed. Nothing was written.".to_owned(), true));
        assert_eq!(words(Line::NotSaved(OutputFailure::Held.why()), "").0, "Not saved: the recording is still open");
        assert!(words(Line::NeedsHardware, "").0.starts_with("This size needs a hardware encoder"));
    }
}
