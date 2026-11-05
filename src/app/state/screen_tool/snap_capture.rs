//! A capture from its cut to its chip. The pixels are cut from the frozen
//! frames before the session closes. The snap output worker encodes the PNG
//! first; the image and the PNG then go on the clipboard outside every
//! handler while the worker saves the PNG where Hexsnap's settings say, so
//! a slow or missing folder never holds the copy back. Once the clipboard
//! and the save have answered, the chip says what became of it. An app
//! whose window refuses captures, and so shows black, is named. A newer
//! capture replaces one under way: its answers are dropped by serial.

// -- Crate Imports --
use super::super::AppState;
use super::snap_chip::KeptCapture;
use super::snap_cut::thumbnail_size;
use super::snap_lines::{CaptureOutcome, capture_face};
use super::snap_output::{SaveTo, SnapOutput, SnapRequest, SnapResult, SnapWork, stem_now};
use super::snap_save::SaveFailure;
use crate::platform::{CopyFailure, ImagePixels, ScreenRectangle, SystemEvent, copy_image, process_facts, window_process};
use crate::render::DpiScale;
use crate::screen_tools::{FileKind, HitWindow, SnapKind, SnapMode, VirtualRect, uncapturable_in};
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
    image: Option<ImagePixels>,
    png: Option<Vec<u8>>,
    thumbnail: Option<ImagePixels>,
    /// What is known so far; `copied` waits for the clipboard.
    outcome: CaptureOutcome,
    /// The clipboard has answered, or holds it from before.
    copied: Option<Result<(), CopyFailure>>,
    /// Where it is saved once encoded; `None` when saving is off.
    save_to: Option<SaveTo>,
    /// A save was asked for and has not answered.
    saving: bool,
    stem: String,
    /// The screen its chip shows on; none where no screen may show one.
    pub(super) screen: Option<ScreenRectangle>,
}

/// The apps among `windows` that refuse capture and show in `area`, by
/// the name of their program; the first one's is said.
pub(super) fn hidden_app(windows: &[HitWindow], area: VirtualRect) -> Option<String> {
    let window = uncapturable_in(windows, area).into_iter().next()?;
    program_name(window.id())
}

/// The file name, without its extension, of the program a window belongs to.
pub(super) fn program_name(window: isize) -> Option<String> {
    let image = process_facts(window_process(window)?).image_path;
    let name = std::path::Path::new(&image).file_stem()?.to_string_lossy().into_owned();
    (!name.is_empty()).then_some(name)
}

impl AppState {
    /// Take `image`, cut from the frozen frames, as a still: encode, then
    /// copy and save as the settings say, and make its thumbnail. `chip` is
    /// the screen its chip shows on, with its DPI.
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
        let outcome = CaptureOutcome { copied: Ok(()), saved: None, hidden_app, fullscreen, thumbnail: None };
        self.screen_tool.snap_serial += 1;
        let serial = self.screen_tool.snap_serial;
        let scale = DpiScale::from_dots_per_inch(dpi);
        let box_size = (scale.logical_to_physical(THUMBNAIL.0) as u32, scale.logical_to_physical(THUMBNAIL.1) as u32);
        let (width, height) = thumbnail_size(&image, box_size);
        let thumbnail = SnapWork::Thumbnail { image: image.clone(), width: width.max(1), height: height.max(1) };
        let encode = SnapWork::Encode(image.clone());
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
        };
        self.screen_tool.snap_pending = Some(pending);
        if !(self.ask_snap_output(SnapRequest { serial, work: encode }) && self.ask_snap_output(SnapRequest { serial, work: thumbnail })) {
            self.screen_tool.snap_pending = None;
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
        };
        self.screen_tool.snap_pending = Some(pending);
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

    /// Hand `request` to the snap output worker, started on first use.
    /// Returns whether it took it.
    pub(super) fn ask_snap_output(&mut self, request: SnapRequest) -> bool {
        if self.screen_tool.snap_output.is_none() {
            match SnapOutput::spawn(self.host.handle().worker_poster()) {
                Ok(worker) => self.screen_tool.snap_output = Some(worker),
                Err(error) => eprintln!("hexway: {error}"),
            }
        }
        let taken = self.screen_tool.snap_output.as_ref().is_some_and(|worker| worker.request(request));
        if !taken {
            eprintln!("hexway: the snap output worker stopped, so the capture is not copied or saved");
            self.screen_tool.snap_output = None;
        }
        taken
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
            let Some(pending) = self.screen_tool.snap_pending.as_mut().filter(|pending| pending.serial == outcome.serial) else {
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
                SnapResult::State(_) | SnapResult::Recognized(_) => {}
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

    /// The pending capture's PNG is back: each step that follows, in order.
    fn follow_encoding(&mut self, png: Vec<u8>) {
        let Some(pending) = self.screen_tool.snap_pending.as_mut() else {
            return;
        };
        pending.png = Some(png.clone());
        let save_to = pending.save_to.take();
        for step in after_encoding(save_to.is_some()) {
            match (step, &save_to) {
                (CaptureStep::Copy, _) => self.copy_capture(png.clone()),
                (CaptureStep::Save, Some(place)) => self.save_pending_capture(png.clone(), place.clone()),
                (CaptureStep::Save, None) => {}
            }
        }
    }

    fn save_pending_capture(&mut self, png: Vec<u8>, save_to: SaveTo) {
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

    /// Put the pending capture's image and `png` on the clipboard, outside
    /// every handler; the answer comes back by the work signal.
    fn copy_capture(&mut self, png: Vec<u8>) {
        let Some((serial, image)) = self.screen_tool.snap_pending.as_mut().and_then(|pending| Some((pending.serial, pending.image.take()?))) else {
            return;
        };
        let owner = self.host.handle();
        let poster = owner.worker_poster();
        let slot = std::rc::Rc::clone(&self.screen_tool.snap_copied);
        let scheduled = owner.run_outside_handler(move || {
            let copied = copy_image(owner, &image, &png);
            if let Err(failure) = &copied {
                eprintln!("hexway: the capture was not copied: {failure}");
            }
            slot.set(Some((serial, copied)));
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        if let Err(error) = scheduled {
            eprintln!("hexway: the capture could not be copied: {error}");
            self.screen_tool.snap_copied.set(Some((serial, Err(CopyFailure::Failed(0)))));
        }
    }

    /// A capture whose clipboard and save have answered: its chip shows, and
    /// it is kept with the chip. While a delay counts, its countdown keeps
    /// the chip.
    fn show_finished_capture(&mut self) {
        let done = |pending: &PendingCapture| pending.copied.is_some() && !pending.saving && pending.save_to.is_none();
        let Some(mut pending) = self.screen_tool.snap_pending.take_if(|pending| done(pending)) else {
            return;
        };
        pending.outcome.copied = pending.copied.unwrap_or(Ok(()));
        let (Some(screen), None) = (pending.screen, &self.screen_tool.snap_delay) else {
            return eprintln!("hexway: a capture finished where its chip cannot show; it was copied and saved as said above");
        };
        let face = capture_face(&pending.outcome, self.catalog());
        self.hide_snap_chip();
        let png = pending.png.unwrap_or_default();
        let kept = KeptCapture { serial: pending.serial, png, thumbnail: pending.thumbnail, outcome: pending.outcome, stem: pending.stem };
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
