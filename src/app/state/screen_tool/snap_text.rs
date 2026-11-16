//! Text mode from its crop to its chip. The crop is cut from the frozen
//! frames before the session closes, and the snap output worker reads it, at
//! the size the recognizer reads best (`recognition_size`). What was read
//! goes on the clipboard outside every handler, marked to stay on this PC,
//! but only while the clipboard holds what it held at the take: text copied
//! meanwhile is never overwritten, and the chip offers the read text to copy
//! instead. Nothing read leaves the clipboard as it was. The chip says which,
//! or that no recognition language is installed. A recognition outlives a
//! screen tool's next trigger, as a capture does; only a newer one replaces
//! it, by serial. While a delay's countdown holds the chip, what a
//! recognition came to waits and shows once the countdown lets the chip go.

// -- Std Imports --
use std::cell::Cell;
use std::rc::Rc;

// -- Crate Imports --
use super::super::AppState;
use super::snap_capture::CopyAnswer;
use super::snap_lines::{TextOutcome, text_face};
use super::snap_output::{SnapRequest, SnapWork};
use crate::platform::{
    CopyFailure, ImagePixels, RecognitionError, ScreenRectangle, SystemEvent, clipboard_sequence, copy_text_local,
    scale_image,
};
use crate::screen_tools::{RecognizedText, recognition_size, recognized};

/// A recognition whose answer is awaited: the screen its chip shows on, the
/// clipboard's sequence number at the take, and the text once read, until
/// the clipboard answers.
pub(super) struct PendingText {
    serial: u64,
    screen: Option<ScreenRectangle>,
    sequence: u32,
    read: Option<RecognizedText>,
}

/// What a recognition came to, waiting for the chip: the outcome, its
/// screen, and the text a Copy action on it copies.
type Parked = (TextOutcome, Option<ScreenRectangle>, Option<RecognizedText>);

/// Text mode's recognition under way, the clipboard's answer for it, and an
/// outcome waiting for the chip.
#[derive(Default)]
pub(super) struct SnapText {
    pending: Option<PendingText>,
    copied: Rc<Cell<CopyAnswer>>,
    parked: Option<Parked>,
}

impl SnapText {
    /// Await the answer to `serial`, in place of any awaited before; the
    /// clipboard held `sequence` at the take.
    fn await_answer(&mut self, serial: u64, screen: Option<ScreenRectangle>, sequence: u32) {
        self.pending = Some(PendingText { serial, screen, sequence, read: None });
    }

    /// Whether a recognition, or the clipboard's answer for its text, is
    /// awaited.
    pub(super) fn awaits(&self) -> bool {
        self.pending.is_some()
    }

    /// Let go of the recognition awaited: its worker has ended.
    pub(super) fn forget(&mut self) {
        self.pending = None;
    }

    /// The recognition awaited, when `serial` is its; `None` for an answer
    /// a newer recognition replaced.
    fn answering(&mut self, serial: u64) -> Option<&mut PendingText> {
        self.pending.as_mut().filter(|pending| pending.serial == serial)
    }

    /// The clipboard's answer for the text awaited, with that text; `None`
    /// while none came, or for text a newer recognition replaced.
    fn copy_answered(&mut self) -> Option<(Result<(), CopyFailure>, PendingText)> {
        let (serial, copied) = self.copied.take()?;
        let pending = self.pending.take_if(|pending| pending.serial == serial)?;
        Some((copied, pending))
    }
}

/// What follows the recognizer's answer.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum TextStep {
    /// Put the text on the clipboard; its chip follows the clipboard's answer.
    Copy(RecognizedText),
    /// Leave the clipboard as it is and say why on the chip.
    Say(TextOutcome),
}

/// What the recognizer's answer `read` leads to, the clipboard holding
/// `sequence_now` where it held `sequence_then` at the take.
pub(super) fn text_step(read: Result<Vec<String>, RecognitionError>, (sequence_then, sequence_now): (u32, u32)) -> TextStep {
    match read {
        Ok(lines) => match recognized(&lines) {
            None => TextStep::Say(TextOutcome::NothingFound),
            Some(text) if sequence_now != sequence_then => TextStep::Say(TextOutcome::ClipboardChanged(text)),
            Some(text) => TextStep::Copy(text),
        },
        Err(RecognitionError::NoLanguage) => TextStep::Say(TextOutcome::NoLanguage),
        Err(RecognitionError::TimedOut | RecognitionError::Failed(_)) => TextStep::Say(TextOutcome::NotRead),
    }
}

/// The lines in `image`, read by `recognize` at the size the rules give for
/// the recognizer's largest side, which `largest` tells. On the worker.
pub(super) fn read_text(
    image: &ImagePixels,
    largest: impl FnOnce() -> Result<u32, RecognitionError>,
    recognize: impl FnOnce(u32, u32, &[u8]) -> Result<Vec<String>, RecognitionError>,
) -> Result<Vec<String>, RecognitionError> {
    let (width, height) = recognition_size(image.width(), image.height(), largest()?);
    if (width, height) == (image.width(), image.height()) {
        return recognize(width, height, image.bytes());
    }
    match scale_image(image, width, height) {
        Ok(sized) => recognize(width, height, sized.bytes()),
        Err(refusal) => {
            eprintln!("hexway: the capture could not be sized for reading its text ({refusal:?})");
            Err(RecognitionError::Failed(0))
        }
    }
}

impl AppState {
    /// Read the text in `image`, cut from the frozen frames; its chip shows
    /// on `screen`.
    pub(super) fn begin_recognition(&mut self, image: ImagePixels, screen: Option<ScreenRectangle>) {
        self.screen_tool.snap_serial += 1;
        let serial = self.screen_tool.snap_serial;
        self.screen_tool.snap_text.await_answer(serial, screen, clipboard_sequence());
        if !self.ask_snap_output(SnapRequest { serial, work: SnapWork::Recognize(image) }) {
            self.screen_tool.snap_text.pending = None;
            self.show_text_chip(TextOutcome::NotRead, screen, None);
        }
    }

    /// The worker's answer to recognition `serial`: text read is noted in
    /// the history and goes on the clipboard while it is unchanged, anything
    /// else is said. An answer a newer recognition replaced is dropped.
    pub(super) fn on_recognized(&mut self, serial: u64, read: Result<Vec<String>, RecognitionError>) {
        if let Err(error) = &read {
            eprintln!("hexway: the capture's text was not read: {error}");
        }
        let Some(sequence) = self.screen_tool.snap_text.answering(serial).map(|pending| pending.sequence) else {
            return;
        };
        let step = text_step(read, (sequence, clipboard_sequence()));
        if let TextStep::Copy(text) | TextStep::Say(TextOutcome::ClipboardChanged(text)) = &step {
            self.note_text_read(&text.text);
        }
        let Some(pending) = self.screen_tool.snap_text.answering(serial) else {
            return;
        };
        match step {
            TextStep::Copy(text) => {
                let words = text.text.clone();
                pending.read = Some(text);
                self.copy_read_text(serial, words);
            }
            TextStep::Say(outcome) => {
                let screen = pending.screen;
                self.screen_tool.snap_text.pending = None;
                let keep = match &outcome {
                    TextOutcome::ClipboardChanged(text) => Some(text.clone()),
                    _ => None,
                };
                self.show_text_chip(outcome, screen, keep);
            }
        }
    }

    /// The chip's Copy: the text it kept goes on the clipboard, as the
    /// person asked, whatever the clipboard holds.
    pub(super) fn copy_kept_text(&mut self) {
        let Some(text) = self.screen_tool.snap_chip.text.take() else {
            return;
        };
        let screen = self.screen_tool.snap_chip.screen;
        self.screen_tool.snap_serial += 1;
        let serial = self.screen_tool.snap_serial;
        let words = text.text.clone();
        self.screen_tool.snap_text.pending = Some(PendingText { serial, screen, sequence: 0, read: Some(text) });
        self.copy_read_text(serial, words);
    }

    /// Put `text` on the clipboard outside every handler; the answer comes
    /// back by the work signal.
    fn copy_read_text(&mut self, serial: u64, text: String) {
        let owner = self.host.handle();
        let poster = owner.worker_poster();
        let slot = Rc::clone(&self.screen_tool.snap_text.copied);
        let scheduled = owner.run_outside_handler(move || {
            let copied = copy_text_local(owner, &text);
            if let Err(failure) = &copied {
                eprintln!("hexway: the capture's text was not copied: {failure}");
            }
            slot.set(Some((serial, copied)));
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        if let Err(error) = scheduled {
            eprintln!("hexway: the capture's text could not be copied: {error}");
            self.screen_tool.snap_text.copied.set(Some((serial, Err(CopyFailure::Failed(0)))));
            self.drain_text_copy();
        }
    }

    /// The clipboard answered for the text awaited: its chip shows, offering
    /// the text again when it was not copied.
    pub(super) fn drain_text_copy(&mut self) {
        let Some((copied, PendingText { screen, read, .. })) = self.screen_tool.snap_text.copy_answered() else {
            return;
        };
        let Some(read) = read else {
            return;
        };
        match copied {
            Ok(()) => self.show_text_chip(TextOutcome::Copied(read), screen, None),
            Err(failure) => self.show_text_chip(TextOutcome::NotCopied(failure), screen, Some(read)),
        }
    }

    /// Show what became of the text on the chip by `screen`, keeping `keep`
    /// for its Copy. While a delay's countdown holds the chip, it waits.
    fn show_text_chip(&mut self, outcome: TextOutcome, screen: Option<ScreenRectangle>, keep: Option<RecognizedText>) {
        let Some(screen) = screen else {
            return eprintln!("{}; no screen is there for its chip", outcome.said());
        };
        if self.screen_tool.snap_delay.is_some() {
            self.screen_tool.snap_text.parked = Some((outcome, Some(screen), keep));
            return;
        }
        let face = text_face(&outcome, self.catalog());
        self.hide_snap_chip();
        self.show_snap_chip(face, screen, false);
        self.screen_tool.snap_chip.text = keep;
    }

    /// The chip is free again: what a recognition came to meanwhile shows.
    pub(super) fn show_parked_text(&mut self) {
        if let Some((outcome, screen, keep)) = self.screen_tool.snap_text.parked.take() {
            self.show_text_chip(outcome, screen, keep);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SnapText, TextStep, read_text, text_step};
    use crate::app::state::screen_tool::snap_lines::TextOutcome;
    use crate::platform::{ComApartment, CopyFailure, ImagePixels, RecognitionError};
    use std::cell::Cell;

    /// The clipboard's sequence number unchanged since the take, and changed.
    const SAME: (u32, u32) = (41, 41);
    const CHANGED: (u32, u32) = (41, 42);

    fn image(width: u32, height: u32) -> ImagePixels {
        ImagePixels::new(width, height, [255, 255, 255, 255].repeat(width as usize * height as usize)).expect("whole pixels")
    }

    fn total(_: u32, _: u32, _: &[u8]) -> Result<Vec<String>, RecognitionError> {
        Ok(vec!["Total".to_owned(), "42".to_owned()])
    }

    #[test]
    fn an_answer_for_a_replaced_recognition_is_dropped_and_a_trigger_keeps_the_one_awaited() {
        let mut text = SnapText::default();
        text.await_answer(1, None, 0);
        // A screen tool's next trigger leaves `SnapText` as it is.
        assert!(text.answering(1).is_some(), "the answer still lands after a trigger");
        text.await_answer(2, None, 0);
        assert!(text.answering(1).is_none(), "a newer recognition replaced it");
        assert!(text.answering(2).is_some());
    }

    #[test]
    fn the_clipboard_s_answer_for_replaced_text_shows_no_chip() {
        let mut text = SnapText::default();
        text.await_answer(1, None, 0);
        text.await_answer(2, None, 0);
        text.copied.set(Some((1, Ok(()))));
        assert!(text.copy_answered().is_none(), "serial 1's answer while 2 is awaited");
        assert!(text.answering(2).is_some(), "2 is still awaited");
        text.copied.set(Some((2, Err(CopyFailure::Busy))));
        let (copied, pending) = text.copy_answered().expect("2's own answer");
        assert_eq!((copied, pending.serial), (Err(CopyFailure::Busy), 2));
        assert!(text.pending.is_none());
    }

    #[test]
    fn text_read_is_copied_only_while_the_clipboard_holds_what_it_held_at_the_take() {
        let read = read_text(&image(400, 300), || Ok(10000), total);
        let TextStep::Copy(copied) = text_step(read, SAME) else { panic!("text read is copied") };
        assert_eq!((copied.text.as_str(), copied.lines), ("Total\r\n42", 2));
        let read = read_text(&image(400, 300), || Ok(10000), total);
        let TextStep::Say(TextOutcome::ClipboardChanged(kept)) = text_step(read, CHANGED) else {
            panic!("the person copied something meanwhile: never overwritten")
        };
        assert_eq!(kept.text, "Total\r\n42", "the chip keeps it to copy");
    }

    #[test]
    fn nothing_found_by_the_engine_leaves_the_clipboard_untouched() {
        for found in [Vec::new(), vec!["   ".to_owned(), String::new()]] {
            for sequences in [SAME, CHANGED] {
                let read = read_text(&image(400, 300), || Ok(10000), |_, _, _| Ok(found.clone()));
                assert_eq!(text_step(read, sequences), TextStep::Say(TextOutcome::NothingFound), "no copy is asked for");
            }
        }
    }

    #[test]
    fn no_language_and_a_failed_or_silent_engine_are_said_and_copy_nothing() {
        let no_language = read_text(&image(400, 300), || Ok(10000), |_, _, _| Err(RecognitionError::NoLanguage));
        assert_eq!(text_step(no_language, SAME), TextStep::Say(TextOutcome::NoLanguage));
        let limit_unknown = read_text(&image(400, 300), || Err(RecognitionError::NoLanguage), |_, _, _| panic!("not asked"));
        assert_eq!(text_step(limit_unknown, SAME), TextStep::Say(TextOutcome::NoLanguage));
        assert_eq!(text_step(Err(RecognitionError::TimedOut), SAME), TextStep::Say(TextOutcome::NotRead));
        assert_eq!(text_step(Err(RecognitionError::Failed(5)), SAME), TextStep::Say(TextOutcome::NotRead));
    }

    #[test]
    fn the_engine_is_handed_the_crop_at_the_size_the_rules_give() {
        let _apartment = ComApartment::enter_multithreaded();
        let handed = Cell::new((0, 0, 0));
        let engine = |width: u32, height: u32, rows: &[u8]| {
            handed.set((width, height, rows.len()));
            Ok(Vec::new())
        };
        read_text(&image(300, 20), || Ok(10000), engine).expect("read");
        assert_eq!(handed.get(), (600, 40, 600 * 40 * 4), "a small crop is read at twice its size");
        read_text(&image(300, 20), || Ok(150), engine).expect("read");
        assert_eq!(handed.get(), (150, 10, 150 * 10 * 4), "past the largest side it is scaled down");
        read_text(&image(400, 300), || Ok(10000), engine).expect("read");
        assert_eq!(handed.get(), (400, 300, 400 * 300 * 4), "as it is otherwise");
    }
}
