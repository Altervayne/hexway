//! A still's history entry from its capture to its last answer: its note is
//! made as it is taken, in the mode of the session it was cut in; it is
//! written once its clipboard and save have answered, whether or not a chip
//! can show; and when a newer capture replaces it first, it waits for its
//! late answer in the history's book of replaced stills, so a still saved to
//! disk is never left out, nor left pointing nowhere. Its history thumbnail
//! is made from the pixels already held for its chip, asked of the output
//! worker once its save is asked (at once when nothing is saved), so the
//! save never queues behind it. The chip's link to the history opens from
//! here too.

// -- Crate Imports --
use super::super::AppState;
use super::active_tool::ActiveTool;
use super::snap_capture::PendingCapture;
use super::snap_chip_place::screen_now;
use super::snap_output::{SnapRequest, SnapResult, SnapWork};
use super::snap_start::capture_mode;
use crate::app::module_history::{CaptureNote, LateAnswer};
use crate::config::CaptureMode;
use crate::config::module_history::HistoryModule;
use crate::platform::{ImagePixels, ScreenRectangle, enumerate_monitors};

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
    /// entry, to be noted when its own answers come. One with nothing more
    /// to come is final for an editor on it, behind its note.
    pub(super) fn await_capture(&mut self, pending: PendingCapture) {
        let Some(replaced) = self.screen_tool.snap_pending.replace(pending) else {
            return;
        };
        let final_now = !replaced.saving && replaced.png.is_some();
        let saved = replaced.outcome.saved.as_ref().and_then(|saved| saved.as_ref().ok().cloned());
        if let Some(note) = replaced.history {
            self.keep_replaced_capture(replaced.serial, note, replaced.png, replaced.saving);
        }
        if final_now {
            self.editor_capture_reached(replaced.serial, saved);
        }
    }

    /// Note `pending`, whose clipboard and save have answered; an editor on
    /// it follows, behind the note.
    pub(super) fn note_finished_capture(&mut self, pending: &mut PendingCapture) {
        let saved = pending.outcome.saved.as_ref().and_then(|saved| saved.as_ref().ok().cloned());
        if let Some(note) = pending.history.as_mut() {
            self.note_capture(note, saved.as_deref(), pending.png.as_ref());
        }
        self.editor_capture_reached(pending.serial, saved);
    }

    /// An answer for still `serial`, no longer the one awaited: a replaced
    /// still's encoding, after which it is never saved, or its save. Either
    /// is final for an editor on it, behind its note.
    pub(super) fn note_late_answer(&mut self, serial: u64, result: SnapResult) {
        let (answer, saved) = match result {
            SnapResult::Encoded(png) => (LateAnswer::Encoded(png), None),
            SnapResult::Saved(saved) => {
                let path = saved.as_ref().ok().cloned();
                (LateAnswer::Saved(saved.ok()), path)
            }
            SnapResult::Thumbnail(_)
            | SnapResult::State(_)
            | SnapResult::Recognized(_)
            | SnapResult::HistoryMaster
            | SnapResult::Skipped => return,
        };
        self.note_late_capture(serial, answer);
        self.editor_capture_reached(serial, saved);
    }

    /// Keep still `serial`'s `image` (its pixels shared, not copied) for its
    /// history thumbnail, when it has an entry to name it by.
    pub(super) fn hold_master(&mut self, serial: u64, image: &ImagePixels, note: Option<&CaptureNote>) {
        if let Some(note) = note {
            self.hold_history_master(serial, image.clone(), note.id().clone());
        }
    }

    /// Ask the output worker for still `serial`'s history thumbnail, behind
    /// its save when one was asked, so the save never waits for it.
    pub(super) fn ask_history_master(&mut self, serial: u64) {
        let Some((image, id)) = self.take_history_master(serial) else {
            return;
        };
        if let Some(folder) = self.history_folder(HistoryModule::Hexsnap) {
            self.ask_snap_output(SnapRequest { serial, work: SnapWork::HistoryMaster { image, id, rev: 0, folder } });
        }
    }

    /// The chip's History link: the panel of the bar on the chip's screen
    /// when that bar shows History, else the history window.
    pub(super) fn open_history_from_chip(&mut self) {
        self.hide_chip_tip();
        let monitors = enumerate_monitors().unwrap_or_default();
        let screens: Vec<(ScreenRectangle, bool)> = monitors.iter().map(|monitor| (monitor.bounds, monitor.is_primary)).collect();
        let screen = self.screen_tool.snap_chip.screen.and_then(|wanted| screen_now(wanted, &screens));
        self.open_history_link(screen);
    }

    /// Still `serial`'s encoding answered `result`: one that failed keeps
    /// no thumbnail; a still a newer capture replaced has its thumbnail
    /// asked now, the awaited one once its save is asked.
    pub(super) fn master_after_encoding(&mut self, serial: u64, result: &SnapResult) {
        let awaited = self.screen_tool.snap_pending.as_ref().is_some_and(|pending| pending.serial == serial);
        match result {
            SnapResult::Encoded(None) => drop(self.take_history_master(serial)),
            SnapResult::Encoded(Some(_)) if !awaited => self.ask_history_master(serial),
            _ => {}
        }
    }
}
