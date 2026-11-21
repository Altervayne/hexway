//! The Text tool's box. A click on the still with Text armed opens one, and a
//! double click on a text mark with Select armed, or Enter on a lone selected
//! one, opens that mark in one. The box types into a `MarkText`. Enter, Esc, a
//! click away and a press on any chrome but the strip's text options and the
//! zoom close it: what it holds becomes a mark, or the mark's new text, in one
//! undo step, and the editor returns to Select. A new box left empty, or
//! holding only white space, leaves nothing and keeps Text armed; a mark so
//! emptied goes. The box is drawn by `text_box_draw`; its clipboard keys,
//! and what the strip shows of it, are `text_clip`'s.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::EditorView;
use super::edit::Edit;
use super::mark_text::{BoxKey, MarkText};
use super::paint_cache::text_inset;
use super::target::EditorTarget;
use super::tools::{NewMark, thickness_width};
use crate::config::EditorTool;
use crate::render::{LogicalPoint, MeasureContext, SizedText};
use crate::screen_tools::{DoubleClick, Document, EditLabel, Hit, Mark, MarkId, MarkKind, Pixel, StillPoint, StillRect, VirtualPoint};

/// How far round the box a press still lands in it, in DIPs.
const BOX_SLACK: f32 = 6.0;

/// An open box: its text and the text it opened with, the mark it edits
/// (none for a new one), its mark's top-left in still pixels, the ink, size
/// and plate it paints with, its text's width and height as last measured,
/// and the capture's scale, which the plate's padding is measured in.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct TextBox {
    pub text: MarkText,
    pub opened: String,
    pub editing: Option<MarkId>,
    pub at: StillPoint,
    pub ink: Pixel,
    pub size: f32,
    pub plate: bool,
    pub extent: (f32, f32),
    pub scale: f32,
}

impl TextBox {
    pub fn sized<'a>(&self, text: &'a str) -> SizedText<'a> {
        SizedText { text, size: self.size, semibold: true }
    }

    /// Where the first line starts: in from the top-left by the plate's padding.
    pub fn origin(&self) -> StillPoint {
        let (across, down) = text_inset(self.scale, self.plate);
        StillPoint { x: self.at.x + across, y: self.at.y + down }
    }

    /// The mark's bounds: the text with the plate's padding round it.
    pub fn bounds(&self) -> StillRect {
        let (across, down) = text_inset(self.scale, self.plate);
        let (width, height) = (self.extent.0 + 2.0 * across, self.extent.1 + 2.0 * down);
        StillRect { left: self.at.x, top: self.at.y, right: self.at.x + width, bottom: self.at.y + height }
    }

    /// A new size or plate, the first line staying where it starts.
    fn restyled(&mut self, size: f32, plate: bool) {
        let origin = self.origin();
        (self.size, self.plate) = (size, plate);
        let (across, down) = text_inset(self.scale, plate);
        self.at = StillPoint { x: origin.x - across, y: origin.y - down };
    }

    /// The character boundary straight above or below the caret; past the
    /// first or last line, the text's start or end.
    fn line_beside(&self, measure: &MeasureContext<'_>, down: bool) -> usize {
        let text = self.text.text();
        let sized = self.sized(&text);
        let (caret, line) = (measure.sized_caret(sized, self.text.caret()), sized.line_height());
        let y = if down { caret.bottom + line / 2.0 } else { caret.top - line / 2.0 };
        match y {
            y if y < 0.0 => 0,
            y if y > sized.lines() as f32 * line => self.text.len(),
            y => measure.sized_hit(sized, LogicalPoint { x: caret.left, y }),
        }
    }
}

/// Whether a press on `target` leaves the box open: the strip's text options,
/// the custom ink's popup, whose colour the box takes, and the zoom.
fn keeps_box(target: EditorTarget) -> bool {
    matches!(
        target,
        EditorTarget::Ink(_)
            | EditorTarget::InkPopup
            | EditorTarget::InkHex
            | EditorTarget::InkTrack(_)
            | EditorTarget::PickInk
            | EditorTarget::Thickness(_)
            | EditorTarget::Plate
            | EditorTarget::ZoomOut
            | EditorTarget::ZoomIn
            | EditorTarget::ZoomMenu
            | EditorTarget::ZoomFit
            | EditorTarget::ZoomChoice(_)
            | EditorTarget::ZoomNote
    )
}

impl EditorView {
    /// Whether a text box is open, which then takes the keyboard.
    pub fn is_typing(&self) -> bool {
        self.text_box.is_some()
    }

    /// A press at `at` with Text armed, no box open and no menu, over the
    /// still: a box opens with its first line's middle there. Whether it did.
    pub fn begin_text(&mut self, at: LogicalPoint) -> bool {
        let free = self.text_box.is_none() && !self.menu_open && !self.zoom_menu_open;
        let starts = self.tool == EditorTool::Text && free && self.over_canvas(at) && self.zoom.still_rect().contains(at);
        if starts {
            let ((ink, size), point, scale) = (self.brush(), self.exact_point(at), self.capture_scale);
            let (across, down) = text_inset(scale, self.plate);
            let line = SizedText { text: "", size, semibold: true }.line_height();
            let corner = StillPoint { x: point.x - across, y: point.y - down - line / 2.0 };
            self.note = None;
            let (text, opened, plate) = (MarkText::default(), String::new(), self.plate);
            self.text_box = Some(TextBox { text, opened, editing: None, at: corner, ink, size, plate, extent: (0.0, line), scale });
        }
        starts
    }

    /// Open the text mark `id` in a box, with the caret after its text.
    fn reopen(&mut self, document: &Document, id: MarkId) -> bool {
        let Some(mark) = document.mark(id) else {
            return false;
        };
        let MarkKind::Text { bounds, text, plate } = &mark.kind else {
            return false;
        };
        let scale = self.capture_scale;
        let (across, down) = text_inset(scale, *plate);
        let extent = ((bounds.width() - 2.0 * across).max(0.0), (bounds.height() - 2.0 * down).max(0.0));
        let (at, edited) = (StillPoint { x: bounds.left, y: bounds.top }, MarkText::new(text));
        let (ink, size, plate, opened) = (mark.ink, mark.width, *plate, edited.text());
        let opened = TextBox { text: edited, opened, editing: Some(id), at, ink, size, plate, extent, scale };
        self.arm(EditorTool::Text);
        (self.text_box, self.note, self.drag) = (Some(opened), None, None);
        true
    }

    /// Enter with Select armed and a lone text mark selected opens it.
    pub(super) fn reopen_selected(&mut self, document: &Document) -> bool {
        match self.selection.as_slice() {
            [id] if self.tool == EditorTool::Select => self.reopen(document, *id),
            _ => false,
        }
    }

    /// A press on the canvas at `at`, `on` the desktop, at `now`: the second
    /// press of a double click on a text mark with Select armed opens it.
    /// Whether it did.
    pub fn reopen_at(&mut self, document: &Document, (at, on): (LogicalPoint, VirtualPoint), (now, rule): (Instant, DoubleClick)) -> bool {
        let near = |place: VirtualPoint| (on.x - place.x).abs() <= rule.apart.0 / 2 && (on.y - place.y).abs() <= rule.apart.1 / 2;
        let last = self.last_press.replace((now, on));
        let double = last.is_some_and(|(then, place)| now.saturating_duration_since(then) <= rule.within && near(place));
        let covered = self.menu_open || self.zoom_menu_open || self.ink_popup.is_some();
        if !double || self.tool != EditorTool::Select || covered || self.text_box.is_some() {
            return false;
        }
        let is_text = |id: MarkId| document.mark(id).is_some_and(|mark| matches!(mark.kind, MarkKind::Text { .. }));
        match self.pick(document, at) {
            Some(Hit::Body(id)) if is_text(id) => {
                self.last_press = None;
                self.reopen(document, id)
            }
            _ => false,
        }
    }

    /// A press while a box is open, at `at` over `target`: inside the box it
    /// places the caret, Shift carrying the selection; on the strip's text
    /// options or the zoom it leaves the box be; anywhere else it closes the
    /// box. Whether the press goes no further: one on the canvas that closed
    /// a box with text in it only closes it.
    pub fn press_while_typing(
        &mut self,
        document: &mut Document,
        measure: &MeasureContext<'_>,
        (target, at): (Option<EditorTarget>, LogicalPoint),
        shift: bool,
    ) -> bool {
        let Some(open) = self.text_box.as_ref() else {
            return false;
        };
        if target.is_some_and(keeps_box) {
            return false;
        }
        let point = self.exact_point(at);
        if target.is_none() && open.bounds().inflated(self.in_still(BOX_SLACK)).contains(point) {
            let (origin, text) = (open.origin(), open.text.text());
            let index = measure.sized_hit(open.sized(&text), LogicalPoint { x: point.x - origin.x, y: point.y - origin.y });
            if let Some(open) = self.text_box.as_mut() {
                open.text.place(index, shift);
            }
            return true;
        }
        self.commit_text(document, measure);
        target.is_none() && self.tool != EditorTool::Text
    }

    /// A key for the open box. Whether the view changed.
    pub fn text_key(&mut self, document: &mut Document, measure: &MeasureContext<'_>, key: BoxKey) -> bool {
        let Some(open) = self.text_box.as_mut() else {
            return false;
        };
        let changed = match key {
            BoxKey::Commit => return self.commit_text(document, measure),
            BoxKey::Revert => {
                let reverted = MarkText::new(&open.opened);
                std::mem::replace(&mut open.text, reverted.clone()) != reverted
            }
            BoxKey::Up { extend } | BoxKey::Down { extend } => {
                let to = open.line_beside(measure, matches!(key, BoxKey::Down { .. }));
                open.text.place(to, extend)
            }
            other => open.text.apply(other),
        };
        self.fit_text(measure) | changed
    }

    /// Measure the open box's text again. Whether its size changed.
    pub fn fit_text(&mut self, measure: &MeasureContext<'_>) -> bool {
        let Some(open) = self.text_box.as_mut() else {
            return false;
        };
        let text = open.text.text();
        let size = measure.sized_extent(open.sized(&text));
        std::mem::replace(&mut open.extent, (size.width, size.height)) != (size.width, size.height)
    }

    /// Close the box. A new one with text becomes a mark, an edited one gives
    /// its mark the new text, ink, size and plate, an emptied one deletes its
    /// mark: one undo step each, and the editor returns to Select with the
    /// mark selected. A new one left empty leaves nothing and Text armed.
    /// Whether the view changed.
    pub fn commit_text(&mut self, document: &mut Document, measure: &MeasureContext<'_>) -> bool {
        self.fit_text(measure);
        let Some(open) = self.text_box.take() else {
            return false;
        };
        let (text, blank) = (open.text.text(), open.text.is_blank());
        let kind = MarkKind::Text { bounds: open.bounds(), text: text.clone(), plate: open.plate };
        match open.editing {
            None if blank => return true,
            None => self.add_mark(document, NewMark { kind, ink: open.ink, width: open.size }),
            Some(id) if blank => self.make_edit(document, &Edit::Delete(vec![id])),
            Some(id) => {
                let same = |mark: &Mark| match &mark.kind {
                    MarkKind::Text { text: was, plate, .. } => (was, *plate, mark.ink, mark.width) == (&text, open.plate, open.ink, open.size),
                    _ => false,
                };
                let edited = |mark: &Mark| if same(mark) { mark.clone() } else { Mark { kind: kind.clone(), ink: open.ink, width: open.size, ..mark.clone() } };
                if let Err(refusal) = document.update(&[id], EditLabel::TextEdited, edited) {
                    self.refused(refusal);
                }
                self.select_only(id);
                self.follow(document);
            }
        }
        self.arm(EditorTool::Select);
        true
    }

    /// A click on the strip's ink, size or plate: the open box takes it. A
    /// box editing a mark flips its own plate; a new one takes the armed one.
    pub(super) fn restyle_box(&mut self, target: EditorTarget) {
        let (scale, plate) = (self.capture_scale, self.plate);
        let ink = match target {
            EditorTarget::Ink(index) => self.ink_colour(index).map(|ink| Pixel { red: ink.red, green: ink.green, blue: ink.blue }),
            _ => None,
        };
        let Some(open) = self.text_box.as_mut() else {
            return;
        };
        match target {
            EditorTarget::Ink(_) => open.ink = ink.unwrap_or(open.ink),
            EditorTarget::Thickness(index) => open.restyled(thickness_width(EditorTool::Text, index, scale), open.plate),
            EditorTarget::Plate => open.restyled(open.size, if open.editing.is_some() { !open.plate } else { plate }),
            _ => {}
        }
    }
}
