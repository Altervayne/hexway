//! A capture from its cut to its chip. The pixels are cut from the frozen
//! frames before the session closes. The snap output worker encodes the PNG
//! first; the image and the PNG then go on the clipboard outside every
//! handler while the worker saves the PNG where Hexsnap's settings say, so
//! a slow or missing folder never holds the copy back. Once the clipboard
//! and the save have answered, the chip says what became of it. An app
//! whose window refuses captures, and so shows black, is named. A newer
//! capture replaces one under way: its answers are dropped by serial. Its
//! history entry is noted as its chip would show, whether or not a chip
//! can, and a later save into a chosen folder points that entry at the file.

// -- Std Imports --
use std::path::PathBuf;
use std::sync::Arc;

// -- Crate Imports --
use super::super::AppState;
use super::snap_cut::thumbnail_size;
use super::snap_lines::{CaptureOutcome, capture_face};
use super::snap_output::{SaveTo, SnapOutput, SnapRequest, SnapResult, SnapWork, stem_now};
use super::snap_save::SaveFailure;
use crate::app::module_history::CaptureNote;
use crate::platform::{CopyFailure, ImagePixels, ScreenRectangle};
use crate::render::DpiScale;
use crate::screen_tools::{FileKind, SnapKind, SnapMode};
use crate::ui::copy::SNAP_NOT_TAKEN;
use crate::ui::{ChipFace, NoteMark, THUMBNAIL};

/// The clipboard's answer for the capture with that serial.
pub(super) type CopyAnswer = Option<(u64, Result<(), CopyFailure>)>;

/// What follows a capture's encoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CaptureStep {
    Copy,
    Save,
}

/// What follows the encoding, in order: the copy first, then the save when
/// saving is on, so the clipboard never waits for the folder.
pub(super) fn after_encoding(saving: bool) -> Vec<CaptureStep> {
    std::iter::once(CaptureStep::Copy).chain(saving.then_some(CaptureStep::Save)).collect()
}

/// A capture whose answers are awaited.
pub(super) struct PendingCapture {
    pub(super) serial: u64,
    /// The image, until it goes on the clipboard.
    pub(super) image: Option<ImagePixels>,
    pub(super) png: Option<Arc<[u8]>>,
    thumbnail: Option<ImagePixels>,
    /// What is known so far; `copied` waits for the clipboard.
    pub(super) outcome: CaptureOutcome,
    /// The clipboard has answered, or holds it from before.
    copied: Option<Result<(), CopyFailure>>,
    /// Where it is saved once encoded; `None` when saving is off.
    save_to: Option<SaveTo>,
    /// A save was asked for and has not answered.
    pub(super) saving: bool,
    pub(super) stem: String,
    /// The screen its chip shows on; none where no screen may show one.
    pub(super) screen: Option<ScreenRectangle>,
    /// Its history entry; none while the clock can name no id.
    pub(super) history: Option<CaptureNote>,
}

/// A capture the chip is about, kept while it shows: its PNG, for a save
/// elsewhere, its thumbnail, what became of it, the name it is saved under
/// and its history entry, by its serial.
pub(super) struct KeptCapture {
    pub(super) serial: u64,
    pub(super) png: Arc<[u8]>,
    pub(super) thumbnail: Option<ImagePixels>,
    pub(super) outcome: CaptureOutcome,
    pub(super) stem: String,
    pub(super) history: Option<CaptureNote>,
}

impl KeptCapture {
    /// Where it was saved, when it was.
    pub(super) fn path(&self) -> Option<PathBuf> {
        self.outcome.saved.as_ref().and_then(|saved| saved.as_ref().ok().cloned())
    }
}

impl AppState {
    /// Take `image`, cut from the frozen frames, as a still: encode, then
    /// copy and save as the settings say, and make its chip's thumbnail and
    /// its history thumbnail. `chip` is the screen its chip shows on, with
    /// its DPI.
    pub(super) fn begin_capture(
        &mut self,
        image: ImagePixels,
        (hidden_app, fullscreen): (Option<String>, bool),
        chip: Option<(ScreenRectangle, u32)>,
    ) {
        let (screen, dpi) = (chip.map(|(screen, _)| screen), chip.map_or(96, |(_, dpi)| dpi));
        let start = self.screen_tool.snap.clone();
        let stem = stem_now(self.catalog(), FileKind::Still);
        let save_to = start.save.then(|| start.folder.clone().map_or(SaveTo::Screenshots, SaveTo::Chosen));
        let outcome = CaptureOutcome { copied: Ok(()), saved: None, hidden_app, fullscreen, thumbnail: None, edit: self.edit_offer(&image), pixels: (image.width(), image.height()), entry: false };
        self.screen_tool.snap_serial += 1;
        let serial = self.screen_tool.snap_serial;
        let scale = DpiScale::from_dots_per_inch(dpi);
        let box_size = (scale.logical_to_physical(THUMBNAIL.0) as u32, scale.logical_to_physical(THUMBNAIL.1) as u32);
        let (width, height) = thumbnail_size(&image, box_size);
        let thumbnail = SnapWork::Thumbnail { image: image.clone(), width: width.max(1), height: height.max(1) };
        let encode = SnapWork::Encode(image.clone());
        let history = self.capture_note(fullscreen, (image.width(), image.height()));
        self.hold_master(serial, &image, history.as_ref());
        let pending = PendingCapture {
            serial,
            image: Some(image),
            png: None,
            thumbnail: None,
            outcome,
            copied: None,
            save_to,
            saving: false,
            stem,
            screen,
            history,
        };
        self.await_capture(pending);
        if !(self.ask_snap_output(SnapRequest { serial, work: encode }) && self.ask_snap_output(SnapRequest { serial, work: thumbnail })) {
            self.screen_tool.snap_pending = None;
            self.take_history_master(serial);
            self.say_capture_not_taken(screen);
        }
    }

    /// The output worker could not take a capture: the chip says so.
    fn say_capture_not_taken(&mut self, screen: Option<ScreenRectangle>) {
        let text = self.catalog().text(SNAP_NOT_TAKEN).to_owned();
        if let Some(screen) = screen.filter(|_| self.screen_tool.snap_delay.is_none()) {
            self.show_snap_chip(ChipFace::Line { mark: NoteMark::None, text, action: None }, screen, false);
        }
    }

    /// Save `kept`, whose folder was just chosen, into `folder`; the
    /// clipboard keeps what it holds.
    pub(super) fn save_capture_into(&mut self, kept: KeptCapture, folder: std::path::PathBuf) {
        let serial = kept.serial;
        let work = SnapWork::Save { png: kept.png.clone(), save_to: SaveTo::Chosen(folder), stem: kept.stem.clone() };
        let screen = self.screen_tool.snap_chip.screen;
        let pending = PendingCapture {
            serial,
            image: None,
            copied: Some(kept.outcome.copied),
            png: Some(kept.png),
            thumbnail: kept.thumbnail,
            outcome: kept.outcome,
            save_to: None,
            saving: true,
            stem: kept.stem,
            screen,
            history: kept.history,
        };
        self.await_capture(pending);
        if !self.ask_snap_output(SnapRequest { serial, work }) {
            self.screen_tool.snap_pending = None;
            self.say_capture_not_taken(screen);
        }
    }

    /// A session ended at `kind`, `mode` and the loupe `on`: what changed is
    /// written to Hexsnap's state, off this thread, and the next session
    /// opens there.
    pub(super) fn keep_snap_state(&mut self, last: (SnapKind, SnapMode, bool)) {
        let changes = self.screen_tool.snap.changes(last);
        (self.screen_tool.snap.kind, self.screen_tool.snap.mode, self.screen_tool.snap.loupe) = last;
        for change in changes {
            if self.ask_snap_output(SnapRequest { serial: 0, work: SnapWork::State(change) }) {
                self.screen_tool.snap_state_writes += 1;
            }
        }
    }

    /// Take the worker's answers and the clipboard's: a capture whose PNG is
    /// back goes on the clipboard and is saved, and one whose clipboard and
    /// save have answered shows its chip; text read goes to Text mode.
    pub(super) fn drain_snap_outputs(&mut self) {
        let answered = self.screen_tool.snap_output.as_ref().map(SnapOutput::answered).unwrap_or_default();
        for outcome in answered {
            if let SnapResult::State(written) = &outcome.result {
                self.screen_tool.snap_state_writes = self.screen_tool.snap_state_writes.saturating_sub(1);
                if let Err(reason) = written {
                    eprintln!("hexway: Hexsnap's {reason}");
                }
                continue;
            }
            if let SnapResult::Recognized(read) = outcome.result {
                self.on_recognized(outcome.serial, read);
                continue;
            }
            self.master_after_encoding(outcome.serial, &outcome.result);
            let Some(pending) = self.screen_tool.snap_pending.as_mut().filter(|pending| pending.serial == outcome.serial) else {
                self.note_late_answer(outcome.serial, outcome.result);
                continue;
            };
            match outcome.result {
                SnapResult::Thumbnail(thumbnail) => {
                    pending.outcome.thumbnail = thumbnail.as_ref().map(|small| (small.width(), small.height()));
                    pending.thumbnail = thumbnail;
                }
                SnapResult::Encoded(Some(png)) => self.follow_encoding(png),
                SnapResult::Encoded(None) => {
                    pending.copied = Some(Err(CopyFailure::Failed(0)));
                    pending.outcome.saved = pending.save_to.take().map(|_| Err(SaveFailure::NotEncoded));
                }
                SnapResult::Saved(saved) => {
                    if let Err(failure) = &saved {
                        eprintln!("hexway: the capture was not saved ({failure:?}); it is kept for the chip's folder choice");
                    }
                    (pending.outcome.saved, pending.saving) = (Some(saved), false);
                }
                SnapResult::State(_) | SnapResult::Recognized(_) | SnapResult::HistoryMaster | SnapResult::Skipped => {}
            }
        }
        if let Some((serial, copied)) = self.screen_tool.snap_copied.take() {
            if let Some(pending) = self.screen_tool.snap_pending.as_mut().filter(|pending| pending.serial == serial) {
                pending.copied = Some(copied);
            }
        }
        self.show_finished_capture();
        self.drain_text_copy();
    }

    /// The pending capture's PNG is back: each step that follows, in order,
    /// then its history thumbnail.
    fn follow_encoding(&mut self, png: Arc<[u8]>) {
        let Some(pending) = self.screen_tool.snap_pending.as_mut() else {
            return;
        };
        pending.png = Some(Arc::clone(&png));
        let (save_to, serial) = (pending.save_to.take(), pending.serial);
        for step in after_encoding(save_to.is_some()) {
            match (step, &save_to) {
                (CaptureStep::Copy, _) => self.copy_capture(png.clone()),
                (CaptureStep::Save, Some(place)) => self.save_pending_capture(png.clone(), place.clone()),
                (CaptureStep::Save, None) => {}
            }
        }
        self.ask_history_master(serial);
    }

    fn save_pending_capture(&mut self, png: Arc<[u8]>, save_to: SaveTo) {
        let Some(pending) = self.screen_tool.snap_pending.as_mut() else {
            return;
        };
        let (serial, stem) = (pending.serial, pending.stem.clone());
        pending.saving = true;
        if !self.ask_snap_output(SnapRequest { serial, work: SnapWork::Save { png, save_to, stem } }) {
            let pending = self.screen_tool.snap_pending.as_mut();
            pending.into_iter().for_each(|pending| (pending.outcome.saved, pending.saving) = (Some(Err(SaveFailure::NoFolder)), false));
        }
    }

    /// A capture whose clipboard and save have answered: it is noted in the
    /// history, its chip shows, and it is kept with the chip. While a delay
    /// counts, its countdown keeps the chip.
    fn show_finished_capture(&mut self) {
        let done = |pending: &PendingCapture| pending.copied.is_some() && !pending.saving && pending.save_to.is_none();
        let Some(mut pending) = self.screen_tool.snap_pending.take_if(|pending| done(pending)) else {
            return;
        };
        pending.outcome.copied = pending.copied.unwrap_or(Ok(())); pending.outcome.entry = pending.history.is_some();
        self.note_finished_capture(&mut pending);
        // Noted while quitting, with no chip to come.
        if self.screen_tool.quitting() {
            return;
        }
        let (Some(screen), None) = (pending.screen, &self.screen_tool.snap_delay) else {
            return eprintln!("hexway: a capture finished where its chip cannot show; it was copied and saved as said above");
        };
        let face = capture_face(&pending.outcome, self.catalog());
        self.hide_snap_chip();
        let png = pending.png.unwrap_or_default();
        let (serial, thumbnail, outcome, stem, history) = (pending.serial, pending.thumbnail, pending.outcome, pending.stem, pending.history);
        let kept = KeptCapture { serial, png, thumbnail, outcome, stem, history };
        self.screen_tool.snap_chip.kept = Some(kept);
        self.show_snap_chip(face, screen, false);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CaptureStep, after_encoding};

    #[test]
    fn the_copy_comes_before_the_save_and_saving_off_saves_nothing() {
        assert_eq!(after_encoding(true), [CaptureStep::Copy, CaptureStep::Save], "a slow folder never holds the copy back");
        assert_eq!(after_encoding(false), [CaptureStep::Copy]);
    }
}
