//! The Text tool's box. A click on the still with Text armed opens one, or
//! on a text mark opens that mark in one with the caret where it landed, and
//! a double click on a text mark with Select armed, or Enter on a lone
//! selected one, opens that mark too. The box types into a `MarkText`.
//! Enter, Esc, a click away and a press on any chrome but the strip's text
//! options and the zoom close it: what it holds becomes a mark, or the mark's
//! new text, in one undo step, and the editor returns to Select. A new box
//! left empty, or holding only white space, leaves nothing and keeps Text
//! armed; a mark so emptied goes. The box is drawn by `text_box_draw`; its
//! clipboard keys, and what the strip shows of it, are `text_clip`'s, and the
//! pointer's presses and drags in it `text_pointer`'s.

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
use crate::screen_tools::{DoubleClick, Document, EditLabel, Handle, Hit, Mark, MarkId, MarkKind, Pixel, StillPoint, StillRect, VirtualPoint};

/// An open box: its text and the text it opened with, the mark it edits
/// (none for a new one), its mark's top-left in still pixels, the ink, size
/// and plate it paints with, the width its lines wrap at, its text's width
/// and height as last measured, and the capture's scale, which the plate's
/// padding is measured in.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct TextBox {
    pub text: MarkText,
    pub opened: String,
    pub editing: Option<MarkId>,
    pub at: StillPoint,
    pub ink: Pixel,
    pub size: f32,
    pub plate: bool,
    pub wrap: Option<f32>,
    pub extent: (f32, f32),
    pub scale: f32,
}

impl TextBox {
    pub fn sized<'a>(&self, text: &'a str) -> SizedText<'a> {
        SizedText { text, size: self.size, semibold: true, wrap: self.wrap }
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
        // The measured height counts the wrapped lines too.
        match y {
            y if y < 0.0 => 0,
            y if y > self.extent.1 => self.text.len(),
            y => measure.sized_hit(sized, LogicalPoint { x: caret.left, y }),
        }
    }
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
            let line = SizedText { text: "", size, semibold: true, wrap: None }.line_height();
            let corner = StillPoint { x: point.x - across, y: point.y - down - line / 2.0 };
            self.note = None;
            self.pause_for_edit();
            let (text, opened, plate, extent) = (MarkText::default(), String::new(), self.plate, (0.0, line));
            self.text_box = Some(TextBox { text, opened, editing: None, at: corner, ink, size, plate, wrap: None, extent, scale });
        }
        starts
    }

    /// Open the text mark `id` in a box, with the caret after its text.
    pub(super) fn reopen(&mut self, document: &Document, id: MarkId) -> bool {
        let Some(mark) = document.mark(id) else {
            return false;
        };
        let MarkKind::Text { bounds, text, plate, wrap } = &mark.kind else {
            return false;
        };
        let scale = self.capture_scale;
        let (across, down) = text_inset(scale, *plate);
        let extent = ((bounds.width() - 2.0 * across).max(0.0), (bounds.height() - 2.0 * down).max(0.0));
        let (at, edited) = (StillPoint { x: bounds.left, y: bounds.top }, MarkText::new(text));
        let (ink, size, plate, wrap, opened) = (mark.ink, mark.width, *plate, *wrap, edited.text());
        let opened = TextBox { text: edited, opened, editing: Some(id), at, ink, size, plate, wrap, extent, scale };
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
    /// press of a double click with Select armed opens a text mark under it,
    /// and on a text's side grip clears its width, measured by `measure`, in
    /// one undo step. Whether it did either.
    pub fn reopen_at(
        &mut self,
        document: &mut Document,
        measure: &MeasureContext<'_>,
        (at, on): (LogicalPoint, VirtualPoint),
        (now, rule): (Instant, DoubleClick),
    ) -> bool {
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
            Some(Hit::Handle(id, Handle::Left | Handle::Right)) if is_text(id) => {
                self.last_press = None;
                self.unwrap_text(document, measure, id)
            }
            _ => false,
        }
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
        self.pause_for_edit();
        let (text, blank) = (open.text.text(), open.text.is_blank());
        let kind = MarkKind::Text { bounds: open.bounds(), text: text.clone(), plate: open.plate, wrap: open.wrap };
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
