//! A still's history entry from its capture to its last answer: its note is
//! made as it is taken, in the mode of the session it was cut in; it is
//! written once its clipboard and save have answered, whether or not a chip
//! can show; and when a newer capture replaces it first, it waits for its
//! late answer in the history's book of replaced stills, so a still saved to
//! disk is never left out, nor left pointing nowhere.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::super::AppState;
use super::active_tool::ActiveTool;
use super::snap_capture::PendingCapture;
use super::snap_output::SnapResult;
use super::snap_start::capture_mode;
use crate::app::module_history::{CaptureNote, LateAnswer};
use crate::config::CaptureMode;

impl AppState {
    /// The history note of a still `size` pixels taken now: in the mode of
    /// the session it was cut in, a fullscreen app's screen in Screen.
    pub(super) fn capture_note(&mut self, fullscreen: bool, size: (u32, u32)) -> Option<CaptureNote> {
        let mode = match self.screen_tool.session.as_ref().map(|session| &session.tool) {
            _ if fullscreen => CaptureMode::Screen,
            Some(ActiveTool::Snap(tool)) => capture_mode(tool.mode()),
            _ => capture_mode(self.screen_tool.snap.mode),
        };
        let (id, created) = self.history_id()?;
        Some(CaptureNote::new(id, created, mode, size))
    }

    /// Await `pending`'s answers; the still it replaces keeps its history
    /// entry, to be noted when its own answers come.
    pub(super) fn await_capture(&mut self, pending: PendingCapture) {
        let Some(replaced) = self.screen_tool.snap_pending.replace(pending) else {
            return;
        };
        if let Some(note) = replaced.history {
            self.keep_replaced_capture(replaced.serial, note, replaced.png, replaced.saving);
        }
    }

    /// Note `pending`, whose clipboard and save have answered.
    pub(super) fn note_finished_capture(&mut self, pending: &mut PendingCapture) {
        let Some(note) = pending.history.as_mut() else {
            return;
        };
        let saved = pending.outcome.saved.as_ref().and_then(|saved| saved.as_ref().ok());
        self.note_capture(note, saved.map(PathBuf::as_path), pending.png.as_ref());
    }

    /// An answer for still `serial`, no longer the one awaited: a replaced
    /// still's encoding or save.
    pub(super) fn note_late_answer(&mut self, serial: u64, result: SnapResult) {
        let answer = match result {
            SnapResult::Encoded(png) => LateAnswer::Encoded(png),
            SnapResult::Saved(saved) => LateAnswer::Saved(saved.ok()),
            SnapResult::Thumbnail(_) | SnapResult::State(_) | SnapResult::Recognized(_) => return,
        };
        self.note_late_capture(serial, answer);
    }
}
