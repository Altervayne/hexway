//! The pointer in an open text box. A press on a text mark with Text armed
//! opens the mark in a box with the caret where it landed. A press inside the
//! box places the caret, Shift carrying the selection from where it was, and
//! a drag from there selects up to the character boundary nearest the
//! pointer, over wrapped lines too; the selection is then copied, cut,
//! replaced or deleted as one the keys made. A press on the strip's text
//! options or the zoom leaves the box be, and one anywhere else closes it.

// -- Crate Imports --
use super::EditorView;
use super::select::Drag;
use super::target::EditorTarget;
use crate::config::EditorTool;
use crate::render::{LogicalPoint, MeasureContext};
use crate::screen_tools::{Document, Hit, MarkId, MarkKind};

/// How far round the box a press still lands in it, in DIPs.
const BOX_SLACK: f32 = 6.0;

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
    /// Whether `at` lies in the open box, or close enough round it.
    pub(super) fn in_box(&self, at: LogicalPoint) -> bool {
        let point = self.exact_point(at);
        self.text_box.as_ref().is_some_and(|open| open.bounds().inflated(self.in_still(BOX_SLACK)).contains(point))
    }

    /// The character boundary of the open box's text nearest `at`, measured
    /// by `measure`.
    fn box_index(&self, measure: &MeasureContext<'_>, at: LogicalPoint) -> Option<usize> {
        let open = self.text_box.as_ref()?;
        let (point, origin, text) = (self.exact_point(at), open.origin(), open.text.text());
        Some(measure.sized_hit(open.sized(&text), LogicalPoint { x: point.x - origin.x, y: point.y - origin.y }))
    }

    /// A press while a box is open, at `at` over `target`: inside the box it
    /// places the caret, Shift carrying the selection, and starts a drag that
    /// selects; on the strip's text options or the zoom it leaves the box be;
    /// anywhere else it closes the box. Whether the press goes no further:
    /// one on the canvas that closed a box with text in it only closes it.
    pub fn press_while_typing(
        &mut self,
        document: &mut Document,
        measure: &MeasureContext<'_>,
        (target, at): (Option<EditorTarget>, LogicalPoint),
        shift: bool,
    ) -> bool {
        if self.text_box.is_none() || target.is_some_and(keeps_box) {
            return false;
        }
        if target.is_none() && self.in_box(at) {
            let index = self.box_index(measure, at);
            if let (Some(open), Some(index)) = (self.text_box.as_mut(), index) {
                open.text.place(index, shift);
            }
            self.drag = Some(Drag::Text);
            return true;
        }
        self.commit_text(document, measure);
        target.is_none() && self.tool != EditorTool::Text
    }

    /// A press at `at` with Text armed, no box open and no menu, on a text
    /// mark: the mark opens in a box with the caret at the boundary nearest
    /// the press, measured by `measure`, and a drag from there selects.
    /// Whether it did.
    pub fn write_into(&mut self, document: &Document, measure: &MeasureContext<'_>, at: LogicalPoint) -> bool {
        let free = self.text_box.is_none() && !self.menu_open && !self.zoom_menu_open;
        if self.tool != EditorTool::Text || !free || !self.over_canvas(at) {
            return false;
        }
        let is_text = |id: MarkId| document.mark(id).is_some_and(|mark| matches!(mark.kind, MarkKind::Text { .. }));
        let id = match self.pick(document, at) {
            Some(Hit::Body(id)) if is_text(id) => id,
            _ => return false,
        };
        let opened = self.reopen(document, id);
        let index = self.box_index(measure, at);
        if let (Some(open), Some(index)) = (self.text_box.as_mut(), index) {
            open.text.place(index, false);
            self.drag = Some(Drag::Text);
        }
        opened
    }

    /// The pointer moved to `at` with the button held from a press in the
    /// open box: the selection runs from where the press left its anchor to
    /// the boundary nearest the pointer. Whether it changed.
    pub fn drag_text(&mut self, measure: &MeasureContext<'_>, at: LogicalPoint) -> bool {
        if self.drag != Some(Drag::Text) {
            return false;
        }
        let index = self.box_index(measure, at);
        match (self.text_box.as_mut(), index) {
            (Some(open), Some(index)) => open.text.place(index, true),
            _ => false,
        }
    }
}
