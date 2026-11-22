//! A text mark's width, set by a drag of one of its side grips with Select
//! armed. Its lines wrap at the width the grip reaches, never under a few
//! sizes of its text nor past the still's edge, and the text measured at that
//! width sets the mark's height, live while the drag lasts. The drag ends as
//! one `Edit::Wrap`, one undo step, and the text keeps the width when it is
//! typed in again; a double click on a side grip clears the width, one undo
//! step too. Here too is where a drag of the pointer is handed out: to
//! a mark in the making, the selection's drag, a text's width and a
//! selection of text in the open box.

// -- Crate Imports --
use super::EditorView;
use super::edit::{Edit, text_fit};
use super::paint_cache::text_inset;
use super::select::Drag;
use crate::render::{LogicalPoint, MeasureContext, SizedText};
use crate::screen_tools::{Document, Handle, Mark, MarkId, MarkKind, StillRect};

/// The least a text's lines wrap at, in sizes of its text.
pub(super) const MIN_WRAP_SIZES: f32 = 2.0;

/// The bounds and wrap width of the text mark `mark` with its `handle` side
/// pulled to `edge`, on a capture taken at `scale` and a still `limit` still
/// pixels wide: the other side and the top stay, and the height is the text's
/// measured by `measure` at that width. None for another mark or grip.
fn wrap_fit(mark: &Mark, (handle, edge): (Handle, f32), (scale, limit): (f32, f32), measure: &MeasureContext<'_>) -> Option<(StillRect, f32)> {
    let MarkKind::Text { bounds, text, plate, .. } = &mark.kind else {
        return None;
    };
    let (across, down) = text_inset(scale, *plate);
    let (reach, room) = match handle {
        Handle::Right => (edge - bounds.left, limit - bounds.left),
        Handle::Left => (bounds.right - edge, bounds.right),
        _ => return None,
    };
    let wrap = (reach.min(room) - 2.0 * across).max(MIN_WRAP_SIZES * mark.width);
    let extent = measure.sized_extent(SizedText { text, size: mark.width, semibold: true, wrap: Some(wrap) });
    let width = wrap + 2.0 * across;
    let (left, right) = if handle == Handle::Right { (bounds.left, bounds.left + width) } else { (bounds.right - width, bounds.right) };
    Some((StillRect { left, top: bounds.top, right, bottom: bounds.top + extent.height + 2.0 * down }, wrap))
}

impl EditorView {
    /// Measure the text a side grip is pulling at the width it reached.
    /// Whether what shows changed.
    pub fn fit_wrap(&mut self, document: &Document, measure: &MeasureContext<'_>) -> bool {
        let Some(Drag::Wrap { id, handle, from, to, grab, fitted }) = self.drag else {
            return false;
        };
        let (scale, limit) = (self.capture_scale, self.still.0 as f32);
        let next = document.mark(id).filter(|_| from != to).and_then(|mark| wrap_fit(mark, (handle, to.x + grab), (scale, limit), measure));
        if let Some(Drag::Wrap { fitted: kept, .. }) = self.drag.as_mut() {
            *kept = next;
        }
        next != fitted
    }

    /// A double click on the side grip of the text mark `id`: its lines no
    /// longer wrap, and it is measured by `measure` anew, one undo step.
    /// Whether it wrapped before.
    pub(super) fn unwrap_text(&mut self, document: &mut Document, measure: &MeasureContext<'_>, id: MarkId) -> bool {
        let wraps = document.mark(id).filter(|mark| matches!(mark.kind, MarkKind::Text { wrap: Some(_), .. }));
        let fit = wraps.and_then(|mark| text_fit(mark, (mark.width, false), self.capture_scale, measure));
        let Some((id, bounds, wrap)) = fit else {
            return false;
        };
        self.drag = None;
        self.make_edit(document, &Edit::Wrap { id, bounds, wrap });
        true
    }

    /// The pointer moved to `at` during an edit's drag: the selection's, a
    /// text's width or a selection of text follows it. Whether what shows
    /// changed.
    pub fn drag_edit(&mut self, document: &Document, measure: &MeasureContext<'_>, at: LogicalPoint, shift: bool) -> bool {
        self.drag_select(at, shift) | self.fit_wrap(document, measure) | self.drag_text(measure, at)
    }

    /// The pointer moved to `at` with the button down: whatever drag is going
    /// follows it. Whether what shows changed.
    pub fn drag_to(&mut self, document: &Document, measure: &MeasureContext<'_>, at: LogicalPoint, shift: bool) -> bool {
        self.drag_mark(at, shift) | self.drag_edit(document, measure, at, shift)
    }
}
