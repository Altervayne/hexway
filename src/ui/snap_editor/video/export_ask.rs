//! The question a close or a quit asks of a window that is exporting, in
//! the status bar in place of the progress: "Stop exporting and close?" (or
//! quit) with Keep exporting, focused as the question opens, and Stop. The
//! two answers take nothing for 300 ms, so the key or the click that asked
//! cannot answer it, and a key held down repeating never does. Keep exporting
//! is a Stay open and Stop a Discard to the window, which closes or ends the
//! quit as it does for the band asking before a close.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::export_status::{ExportAct, INSET};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ButtonKind, ButtonState, SMALL_BUTTON_HEIGHT, button_width, draw_button, draw_focus_ring};
use crate::ui::copy::{VIDEO_KEEP_EXPORTING, VIDEO_STOP_CLOSE, VIDEO_STOP_CLOSE_ASK, VIDEO_STOP_QUIT, VIDEO_STOP_QUIT_ASK};
use crate::ui::snap_editor::target::{EditorOutcome, EditorTarget};
use crate::ui::snap_editor::{BandKey, EditorView};

/// How long the question waits before it takes an answer.
pub(super) const ARM_AFTER: Duration = Duration::from_millis(300);
/// The gap between the question and its buttons and between the buttons.
const GAP: f32 = 8.0;
/// A button's own corners, which the focus ring follows.
const BUTTON_RADIUS: f32 = 6.0;

/// The question while it shows: when it opened, whether it is a quit's, and
/// the answer in focus.
#[derive(Clone, Copy, Debug)]
pub(super) struct StopAsk {
    opened: Instant,
    quit: bool,
    focus: ExportAct,
}

impl StopAsk {
    /// Whether it takes an answer at `now`.
    pub(super) fn armed(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.opened) >= ARM_AFTER
    }
}

/// The two buttons, Keep exporting then Stop, ending at the right inset,
/// 24 tall and centred on `status`, each `widths` across.
pub(super) fn ask_buttons(status: LogicalRect, widths: [f32; 2]) -> [LogicalRect; 2] {
    let middle = (status.top + status.bottom) / 2.0;
    let (top, bottom) = (middle - SMALL_BUTTON_HEIGHT / 2.0, middle + SMALL_BUTTON_HEIGHT / 2.0);
    let stop_left = status.right - INSET - widths[1];
    let keep_left = stop_left - GAP - widths[0];
    [
        LogicalRect { left: keep_left, top, right: keep_left + widths[0], bottom },
        LogicalRect { left: stop_left, top, right: status.right - INSET, bottom },
    ]
}

impl EditorView {
    /// Ask whether to stop the export before the window closes, or before
    /// the quit goes on when `quit`: the question shows with Keep exporting
    /// focused. Whether it showed already.
    pub fn ask_stop_export(&mut self, quit: bool, now: Instant) -> bool {
        let Some(export) = self.video.as_mut().and_then(|video| video.export.as_mut()) else {
            return false;
        };
        if export.ask.is_some() {
            return true;
        }
        export.ask = Some(StopAsk { opened: now, quit, focus: ExportAct::Keep });
        false
    }

    /// Whether the question shows.
    pub fn asks_stop(&self) -> bool {
        self.video.as_ref().and_then(|video| video.export.as_ref()).is_some_and(|export| export.ask.is_some())
    }

    /// `key` on the question at `now`: Esc keeps exporting, Enter answers
    /// with the focused button, the rest move the focus. Nothing before it
    /// is armed.
    pub fn stop_key(&mut self, key: BandKey, now: Instant) -> EditorOutcome {
        let Some(ask) = self.video.as_mut().and_then(|video| video.export.as_mut()).and_then(|export| export.ask.as_mut()) else {
            return EditorOutcome::Nothing;
        };
        if !ask.armed(now) {
            return EditorOutcome::Nothing;
        }
        match key {
            BandKey::Cancel => self.answer_stop(ExportAct::Keep, now),
            BandKey::Answer => {
                let focus = ask.focus;
                self.answer_stop(focus, now)
            }
            BandKey::Next | BandKey::Previous => {
                ask.focus = if ask.focus == ExportAct::Keep { ExportAct::Stop } else { ExportAct::Keep };
                EditorOutcome::Nothing
            }
        }
    }

    /// What a press on the export's part of the status bar asks at `now`.
    pub(in crate::ui::snap_editor) fn activate_export(&mut self, act: ExportAct, now: Instant) -> EditorOutcome {
        match act {
            ExportAct::Keep | ExportAct::Stop => self.answer_stop(act, now),
            ExportAct::Cancel | ExportAct::Retry | ExportAct::ShowInFolder => EditorOutcome::Export(act),
        }
    }

    /// The question answered with `act`, once it is armed: it goes.
    fn answer_stop(&mut self, act: ExportAct, now: Instant) -> EditorOutcome {
        let Some(export) = self.video.as_mut().and_then(|video| video.export.as_mut()) else {
            return EditorOutcome::Nothing;
        };
        if !export.ask.is_some_and(|ask| ask.armed(now)) {
            return EditorOutcome::Nothing;
        }
        export.ask = None;
        if act == ExportAct::Stop { EditorOutcome::Discard } else { EditorOutcome::StayOpen }
    }

    /// Draw the question in `status`, recording its two buttons.
    pub(super) fn draw_stop_ask(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        (status, ask): (LogicalRect, StopAsk),
    ) -> Result<(), RenderError> {
        let (question, stop) = if ask.quit { (VIDEO_STOP_QUIT_ASK, VIDEO_STOP_QUIT) } else { (VIDEO_STOP_CLOSE_ASK, VIDEO_STOP_CLOSE) };
        let labels = [catalog.text(VIDEO_KEEP_EXPORTING), catalog.text(stop)];
        let boxes = ask_buttons(status, labels.map(|label| button_width(context, label, true)));
        let words = LogicalRect { left: status.left + INSET, right: boxes[0].left - GAP * 2.0, ..status };
        context.with_clip(words, |context| {
            context.draw_text(catalog.text(question), TextStyle::Caption, words, palette.text_primary, TextAlignment::Leading)
        })?;
        for ((act, bounds), label) in [ExportAct::Keep, ExportAct::Stop].into_iter().zip(boxes).zip(labels) {
            let target = EditorTarget::Export(act);
            let (hovered, pressed) = self.is_hot(target);
            let state = ButtonState { hovered, pressed, small: true, ..ButtonState::default() };
            draw_button(context, palette, style, bounds, label, ButtonKind::Plain, state)?;
            if act == ask.focus {
                draw_focus_ring(context, palette, style, bounds, BUTTON_RADIUS)?;
            }
            self.hits.push((bounds, target));
        }
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ARM_AFTER, ask_buttons};
    use crate::config::EditorState;
    use crate::render::LogicalRect;
    use crate::ui::snap_editor::target::EditorOutcome;
    use crate::ui::snap_editor::video::{ExportAct, VideoView};
    use crate::ui::snap_editor::{BandKey, EditorView};
    use std::time::{Duration, Instant};

    fn asking(quit: bool, at: Instant) -> EditorView {
        let mut view = EditorView::restored_video(&EditorState::default(), (1920, 1080), 96, VideoView::editing((960, 540), false, true));
        view.begin_export();
        assert!(!view.ask_stop_export(quit, at), "shown now");
        view
    }

    #[test]
    fn the_question_opens_on_keep_exporting_and_a_second_ask_changes_nothing() {
        let at = Instant::now();
        let mut view = asking(false, at);
        assert!(view.asks_stop() && view.ask_stop_export(true, at), "asked again: it shows already");
        let late = at + ARM_AFTER;
        assert_eq!(view.stop_key(BandKey::Answer, late), EditorOutcome::StayOpen, "Keep exporting is focused");
        assert!(!view.asks_stop() && view.is_exporting(), "answered: the export goes on");
    }

    #[test]
    fn nothing_answers_for_300_ms_whatever_key_or_click_opened_it() {
        let at = Instant::now();
        let early = at + ARM_AFTER - Duration::from_millis(1);
        for key in [BandKey::Cancel, BandKey::Answer, BandKey::Next] {
            let mut view = asking(false, at);
            assert_eq!(view.stop_key(key, early), EditorOutcome::Nothing, "{key:?} before it arms");
            assert!(view.asks_stop());
        }
        let mut view = asking(true, at);
        assert_eq!(view.activate_export(ExportAct::Stop, early), EditorOutcome::Nothing, "a click is as early as a key");
        assert_eq!(view.activate_export(ExportAct::Stop, at + ARM_AFTER), EditorOutcome::Discard, "armed: Stop is a Discard");
        assert!(!view.asks_stop());
    }

    #[test]
    fn the_focus_walks_between_the_two_and_esc_keeps_exporting_whatever_is_focused() {
        let at = Instant::now();
        let late = at + ARM_AFTER;
        let mut view = asking(false, at);
        assert_eq!(view.stop_key(BandKey::Next, late), EditorOutcome::Nothing);
        assert_eq!(view.stop_key(BandKey::Answer, late), EditorOutcome::Discard, "Stop is focused now");
        let mut view = asking(false, at);
        view.stop_key(BandKey::Previous, late);
        assert_eq!(view.stop_key(BandKey::Cancel, late), EditorOutcome::StayOpen);
        assert_eq!(view.stop_key(BandKey::Answer, late), EditorOutcome::Nothing, "no question: no answer");
    }

    #[test]
    fn the_buttons_end_16_from_the_right_8_apart_and_24_tall() {
        let status = LogicalRect { left: 0.0, top: 568.0, right: 720.0, bottom: 600.0 };
        let [keep, stop] = ask_buttons(status, [110.0, 90.0]);
        assert_eq!(stop.right, 704.0);
        assert_eq!(keep.right + 8.0, stop.left);
        assert_eq!((keep.width(), stop.width(), keep.height()), (110.0, 90.0, 24.0));
        assert_eq!((keep.top, keep.bottom), (572.0, 596.0), "centred on the bar");
    }
}
