//! The band under the strip that asks before an edited capture closes: its
//! question at the left, then Save (Copy with saving off), Discard and
//! Cancel at its right end, Cancel focused as it opens. Save acts as Done
//! does, with the remembered choice; Discard closes without writing; Cancel
//! keeps the window open. Esc is Cancel, Enter answers with the focused
//! button, and Tab and the arrows move the focus along the three. A held key
//! repeating never answers it, so the key that asked to close cannot accept
//! the band; a close asked again while it shows changes nothing.

// -- Crate Imports --
use super::target::{EditorOutcome, EditorTarget};
use super::EditorView;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalPoint, LogicalRect, MeasureContext, RenderContext, TextAlignment, TextStyle};
use crate::screen_tools::Document;
use crate::ui::controls::{BUTTON_HEIGHT, ButtonKind, ButtonState, draw_button, draw_focus_ring};
use crate::ui::copy::{
    EDITOR_CANCEL, EDITOR_CLOSE_COPY_ASK, EDITOR_CLOSE_DISCARD, EDITOR_CLOSE_SAVE, EDITOR_CLOSE_SAVE_ASK, EDITOR_COPY,
};

/// The band's height, its room at either end, the gap between its parts and
/// the room round a button's word.
pub(super) const BAND_HEIGHT: f32 = 48.0;
const BAND_INSET: f32 = 12.0;
const BAND_GAP: f32 = 8.0;
const PADDING: f32 = 12.0;
/// A button's own corners, which the focus ring follows.
const BUTTON_RADIUS: f32 = 6.0;

/// A button of the band, in the order it shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandChoice {
    Save,
    Discard,
    Cancel,
}

const CHOICES: [BandChoice; 3] = [BandChoice::Save, BandChoice::Discard, BandChoice::Cancel];

/// A key the band takes while it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandKey {
    /// Tab, or the right or down arrow.
    Next,
    /// Shift+Tab, or the left or up arrow.
    Previous,
    /// Enter: the focused button acts.
    Answer,
    /// Esc.
    Cancel,
}

/// The three buttons, right to left from `right`, centred on `middle`, each
/// `widths` across in the order they show.
fn band_buttons(right: f32, middle: f32, widths: [f32; 3]) -> [LogicalRect; 3] {
    let (top, bottom) = (middle - BUTTON_HEIGHT / 2.0, middle + BUTTON_HEIGHT / 2.0);
    let cancel_left = right - widths[2];
    let discard_left = cancel_left - BAND_GAP - widths[1];
    let save_left = discard_left - BAND_GAP - widths[0];
    [
        LogicalRect { left: save_left, top, right: save_left + widths[0], bottom },
        LogicalRect { left: discard_left, top, right: discard_left + widths[1], bottom },
        LogicalRect { left: cancel_left, top, right, bottom },
    ]
}

impl EditorView {
    /// Ask before closing: the band shows with Cancel focused, and a menu,
    /// the ink popup or a press held goes. Whether it was showing already.
    pub fn ask_close(&mut self) -> bool {
        if self.band.is_some() {
            return true;
        }
        self.band = Some(BandChoice::Cancel);
        (self.menu_open, self.zoom_menu_open, self.focus, self.pressed) = (false, false, None, None);
        self.close_ink_popup();
        false
    }

    /// Whether the band shows.
    pub fn asks_close(&self) -> bool {
        self.band.is_some()
    }

    /// The band's button at `point`, from the last frame: while the band
    /// shows, nothing under it or round it answers the pointer.
    pub fn band_target_at(&self, point: LogicalPoint) -> Option<EditorTarget> {
        self.target_at(point).filter(|target| matches!(target, EditorTarget::Band(_)))
    }

    /// Whether `document` holds edits a close would lose: a change since it
    /// was written, a crop being drawn, or an open text box.
    pub fn holds_edits(&self, document: &Document) -> bool {
        document.is_dirty() || self.crop.has_draft() || self.is_typing()
    }

    /// A close is asked: an open text box is committed first, measured with
    /// `measure`, so its text is an edit like any other. Whether `document`
    /// then holds edits.
    pub fn settle_for_close(&mut self, document: &mut Document, measure: &MeasureContext<'_>) -> bool {
        if self.is_typing() {
            self.commit_text(document, measure);
        }
        self.holds_edits(document)
    }

    /// `key` on the band, its answer acted on as a click's is: Save applies
    /// a crop being drawn before the output reads the document.
    pub fn band_key_on(&mut self, key: BandKey, document: &mut Document, measure: &MeasureContext<'_>) -> EditorOutcome {
        let outcome = self.band_key(key);
        self.act(document, measure, outcome);
        outcome
    }

    /// `key` on the band: Esc and Cancel keep the window, Enter answers with
    /// the focused button, the rest move the focus.
    pub fn band_key(&mut self, key: BandKey) -> EditorOutcome {
        let Some(focused) = self.band else {
            return EditorOutcome::Nothing;
        };
        let at = CHOICES.iter().position(|choice| *choice == focused).unwrap_or(2);
        match key {
            BandKey::Cancel => self.answer_band(BandChoice::Cancel),
            BandKey::Answer => self.answer_band(focused),
            BandKey::Next => {
                self.band = Some(CHOICES[(at + 1) % CHOICES.len()]);
                EditorOutcome::Nothing
            }
            BandKey::Previous => {
                self.band = Some(CHOICES[(at + CHOICES.len() - 1) % CHOICES.len()]);
                EditorOutcome::Nothing
            }
        }
    }

    /// The band answered with `choice`, and goes: Save is Done with its
    /// remembered choice, which with saving off is the clipboard.
    pub(super) fn answer_band(&mut self, choice: BandChoice) -> EditorOutcome {
        self.band = None;
        match choice {
            BandChoice::Save => EditorOutcome::Done(self.done_choice()),
            BandChoice::Discard => EditorOutcome::Discard,
            BandChoice::Cancel => EditorOutcome::StayOpen,
        }
    }

    /// Draw the band in `band`, recording its buttons.
    pub(super) fn draw_band(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        band: LogicalRect,
    ) -> Result<(), RenderError> {
        let Some(focused) = self.band else {
            return Ok(());
        };
        context.fill_rect(band, palette.surface_raised)?;
        let scale = context.dpi_scale();
        let bottom = scale.snap(band.bottom) - scale.device_pixel();
        context.fill_rect(LogicalRect { top: bottom, bottom: bottom + scale.device_pixel(), ..band }, palette.stroke_strong)?;
        let (ask, save) = match self.saving {
            true => (EDITOR_CLOSE_SAVE_ASK, EDITOR_CLOSE_SAVE),
            false => (EDITOR_CLOSE_COPY_ASK, EDITOR_COPY),
        };
        let labels = [catalog.text(save), catalog.text(EDITOR_CLOSE_DISCARD), catalog.text(EDITOR_CANCEL)];
        let strong = |index: usize| if index == 0 { TextStyle::CaptionStrong } else { TextStyle::Caption };
        let widths: [f32; 3] = std::array::from_fn(|index| context.measure_text(labels[index], strong(index)).width.ceil() + PADDING * 2.0);
        let middle = (band.top + band.bottom) / 2.0;
        let boxes = band_buttons(band.right - BAND_INSET, middle, widths);
        let words = LogicalRect { left: band.left + BAND_INSET, right: boxes[0].left - BAND_GAP, ..band };
        context.with_clip(words, |context| {
            context.draw_text(catalog.text(ask), TextStyle::BodyStrong, words, palette.text_primary, TextAlignment::Leading)
        })?;
        for ((choice, bounds), label) in CHOICES.into_iter().zip(boxes).zip(labels) {
            let target = EditorTarget::Band(choice);
            let (hovered, pressed) = self.is_hot(target);
            let state = ButtonState { hovered, pressed, ..ButtonState::default() };
            match choice {
                BandChoice::Save => draw_button(context, palette, style, bounds, label, ButtonKind::Accent, state)?,
                BandChoice::Discard => {
                    draw_button(context, palette, style, bounds, "", ButtonKind::Plain, state)?;
                    context.draw_text(label, TextStyle::Caption, bounds, palette.written.critical, TextAlignment::Center)?;
                }
                BandChoice::Cancel => draw_button(context, palette, style, bounds, label, ButtonKind::Plain, state)?,
            }
            if choice == focused {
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
    use super::{BAND_GAP, BandChoice, BandKey, band_buttons};
    use crate::config::{EditorDone, EditorState, EditorTool};
    use crate::render::{LogicalPoint, LogicalRect, RenderDevice};
    use crate::screen_tools::{Document, VirtualRect};
    use crate::ui::snap_editor::{BoxKey, EditorOutcome, EditorTarget, EditorView};

    fn view(saving: bool) -> EditorView {
        let remembered = EditorState { done: EditorDone::Both, ..EditorState::default() };
        EditorView::restored(&remembered, (800, 450), 96, saving)
    }

    #[test]
    fn the_band_opens_on_cancel_and_a_second_ask_leaves_it_as_it_is() {
        let mut view = view(true);
        view.menu_open = true;
        assert!(!view.ask_close(), "shown now");
        assert_eq!(view.band, Some(BandChoice::Cancel));
        assert!(!view.menu_open, "Done's menu goes");
        view.band_key(BandKey::Previous);
        assert!(view.ask_close(), "a held Alt+F4 or Ctrl+W asks again");
        assert_eq!(view.band, Some(BandChoice::Discard), "and moves nothing");
    }

    #[test]
    fn enter_answers_with_the_focused_button_and_the_focus_walks_round_the_three() {
        let mut view = view(true);
        view.ask_close();
        assert_eq!(view.band_key(BandKey::Answer), EditorOutcome::StayOpen, "Cancel is focused");
        assert!(!view.asks_close());
        view.ask_close();
        view.band_key(BandKey::Next);
        assert_eq!(view.band, Some(BandChoice::Save), "past the last comes the first");
        assert_eq!(view.band_key(BandKey::Answer), EditorOutcome::Done(EditorDone::Both), "the remembered choice");
        view.ask_close();
        view.band_key(BandKey::Previous);
        assert_eq!(view.band_key(BandKey::Answer), EditorOutcome::Discard);
        view.ask_close();
        view.band_key(BandKey::Previous);
        assert_eq!(view.band_key(BandKey::Cancel), EditorOutcome::StayOpen, "Esc is Cancel whatever is focused");
        assert_eq!(view.band_key(BandKey::Answer), EditorOutcome::Nothing, "no band: no answer");
    }

    #[test]
    fn with_saving_off_save_is_the_copy_and_a_click_answers_like_a_key() {
        let mut view = view(false);
        view.ask_close();
        view.press(Some(EditorTarget::Band(BandChoice::Save)));
        assert_eq!(view.release(Some(EditorTarget::Band(BandChoice::Save))), EditorOutcome::Done(EditorDone::Replace));
        assert!(!view.asks_close(), "answered");
    }

    #[test]
    fn while_the_band_shows_only_its_own_buttons_answer_the_pointer() {
        let mut view = view(true);
        let rect = |left: f32| LogicalRect { left, top: 85.0, right: left + 40.0, bottom: 133.0 };
        let save = EditorTarget::Band(BandChoice::Save);
        view.hits = vec![(rect(0.0), EditorTarget::Copy), (rect(100.0), EditorTarget::DoneMenu), (rect(100.0), save)];
        let at = |x: f32| LogicalPoint { x, y: 100.0 };
        assert_eq!(view.band_target_at(at(120.0)), Some(save), "drawn last, over Done's chevron");
        assert_eq!(view.band_target_at(at(20.0)), None, "Copy round the band");
        assert_eq!(view.band_target_at(at(300.0)), None, "the canvas");
    }

    #[test]
    fn an_open_text_box_and_a_crop_being_drawn_are_edits_and_save_by_key_writes_them_in() {
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let mut view = EditorView::restored(&EditorState::default(), (400, 300), 96, true);
        view.zoom.set_canvas(LogicalRect { left: 53.0, top: 85.0, right: 1000.0, bottom: 608.0 });
        let mut document = Document::new(400, 300).expect("a document");
        // The still's (200, 150) lies under (526.5, 346.5) at 100 percent.
        let over = |x: f32, y: f32| LogicalPoint { x: 326.5 + x, y: 196.5 + y };
        assert!(!view.holds_edits(&document), "untouched: Esc just closes");
        view.arm(EditorTool::Text);
        assert!(view.begin_text(over(100.0, 100.0)));
        view.text_key(&mut document, &measure, BoxKey::Type('a'));
        assert!(view.holds_edits(&document), "the open box counts");
        assert!(view.settle_for_close(&mut document, &measure), "committed, it is an edit");
        assert!(!view.is_typing() && document.marks().len() == 1, "its text is a mark");
        document.mark_saved();
        view.arm(EditorTool::Crop);
        assert!(view.begin_mark(over(400.0, 300.0)));
        view.drag_mark(over(300.0, 200.0), false);
        view.end_mark(over(300.0, 200.0), false);
        assert!(!document.is_dirty() && view.holds_edits(&document), "a crop being drawn counts");
        view.ask_close();
        assert_eq!(view.band_key_on(BandKey::Next, &mut document, &measure), EditorOutcome::Nothing);
        assert_eq!(view.band_key_on(BandKey::Answer, &mut document, &measure), EditorOutcome::Done(EditorDone::Replace));
        assert_eq!(document.crop(), Some(VirtualRect { left: 0, top: 0, right: 300, bottom: 200 }), "applied before the output reads it");
    }

    #[test]
    fn the_buttons_end_at_the_right_inset_8_apart_and_28_tall() {
        let [save, discard, cancel] = band_buttons(708.0, 109.0, [64.0, 70.0, 66.0]);
        assert_eq!(cancel.right, 708.0);
        assert_eq!((discard.right + BAND_GAP, save.right + BAND_GAP), (cancel.left, discard.left));
        assert_eq!((save.width(), discard.width(), cancel.width()), (64.0, 70.0, 66.0));
        assert_eq!((cancel.top, cancel.bottom), (95.0, 123.0));
    }
}
