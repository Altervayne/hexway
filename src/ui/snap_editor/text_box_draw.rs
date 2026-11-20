//! An open text box as drawn. Its text is painted by `paint` as the mark it
//! will be, from `box_mark`, in the document's place of the mark it edits or
//! over all for a new one. Over the still the view draws the rest, which never
//! reaches the image: a one device pixel accent frame 2 DIPs outside the box,
//! as a selected mark's, the selection's washes, the caret, and the hint in an
//! empty box on a backing of the chrome's surface, all clipped to the still.
//! The caret's place in the window is also where the system caret
//! goes, so a magnifier or an input method's window follows the typing.

// -- Crate Imports --
use super::EditorView;
use super::paint::label_on;
use super::text_box::TextBox;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Color, Error as RenderError, LogicalPoint, LogicalRect, MeasureContext, RenderContext, Shape, SizedText};
use crate::screen_tools::{Mark, MarkId, MarkKind, StillPoint};
use crate::ui::copy::EDITOR_TYPE_TEXT;

/// How far out the frame stands and the caret's width, in DIPs.
const FRAME_OUTSET: f32 = 2.0;
const CARET_WIDTH: f32 = 2.0;
/// How much of the size a selected line break shows as, past its line's end.
const BREAK_SHARE: f32 = 0.3;

impl TextBox {
    /// The colour the text and the caret take: the readable one on the plate,
    /// else the ink.
    fn text_colour(&self) -> Color {
        let ink = Color::from_rgb8(self.ink.red, self.ink.green, self.ink.blue);
        if self.plate && !self.text.is_blank() { label_on(ink) } else { ink }
    }

    /// The selection's washes, one a line, in still pixels from the first
    /// line's start; a selected break shows a little past its line's end.
    fn washes(&self, measure: &MeasureContext<'_>) -> Vec<LogicalRect> {
        let (from, to) = self.text.selected();
        let text = self.text.text();
        let sized = self.sized(&text);
        let mut washes = Vec::new();
        let mut start = 0;
        for line in text.split('\n') {
            let end = start + line.chars().count();
            if from < to && from <= end && to > start {
                let left = measure.sized_caret(sized, from.max(start));
                let right = measure.sized_caret(sized, to.min(end)).left + if to > end { self.size * BREAK_SHARE } else { 0.0 };
                washes.push(LogicalRect { right, ..left });
            }
            start = end + 1;
        }
        washes
    }
}

impl EditorView {
    /// The open box as a mark, for the canvas to paint as the others: in
    /// place of the mark it edits, or with the id 0 over all. A new empty
    /// box paints nothing, and an empty one no plate.
    pub(super) fn box_mark(&self) -> Option<Mark> {
        let open = self.text_box.as_ref()?;
        let text = open.text.text();
        if open.editing.is_none() && text.is_empty() {
            return None;
        }
        let kind = MarkKind::Text { bounds: open.bounds(), plate: open.plate && !open.text.is_blank(), text };
        Some(Mark::new(open.editing.unwrap_or(MarkId(0)), kind, open.ink, open.size))
    }

    /// `rect`, in still pixels from `origin`, in the window's DIPs.
    fn on_window(&self, origin: StillPoint, rect: LogicalRect) -> LogicalRect {
        let view = self.zoom.placement();
        let x = |at: f32| view.origin.x + (origin.x + at) * view.scale;
        let y = |at: f32| view.origin.y + (origin.y + at) * view.scale;
        LogicalRect { left: x(rect.left), top: y(rect.top), right: x(rect.right), bottom: y(rect.bottom) }
    }

    /// The caret of the open box in the window's DIPs, as wide as it is drawn.
    pub fn text_caret(&self, measure: &MeasureContext<'_>) -> Option<LogicalRect> {
        let open = self.text_box.as_ref()?;
        let text = open.text.text();
        let caret = self.on_window(open.origin(), measure.sized_caret(open.sized(&text), open.text.caret()));
        Some(LogicalRect { left: caret.left - CARET_WIDTH / 2.0, right: caret.left + CARET_WIDTH / 2.0, ..caret })
    }

    /// Draw the open box's frame, selection, caret and hint over the canvas.
    pub(super) fn draw_text_box(
        &self,
        context: &mut RenderContext<'_>,
        (palette, catalog): (&Palette, &Catalog),
        canvas: LogicalRect,
    ) -> Result<(), RenderError> {
        let Some(open) = self.text_box.as_ref() else {
            return Ok(());
        };
        let hint = SizedText { text: catalog.text(EDITOR_TYPE_TEXT), size: open.size * self.zoom.per_pixel(), semibold: true };
        let (washes, caret, hint_extent) = {
            let measure = context.measure_context();
            (open.washes(&measure), self.text_caret(&measure), measure.sized_extent(hint))
        };
        let still = self.zoom.still_rect();
        let shown = LogicalRect {
            left: canvas.left.max(still.left),
            top: canvas.top.max(still.top),
            right: canvas.right.min(still.right),
            bottom: canvas.bottom.min(still.bottom),
        };
        let bounds = open.bounds();
        let corner = StillPoint { x: bounds.left, y: bounds.top };
        let whole = LogicalRect { left: 0.0, top: 0.0, right: bounds.width(), bottom: bounds.height() };
        let frame = self.on_window(corner, whole);
        let outside = LogicalRect {
            left: frame.left - FRAME_OUTSET,
            top: frame.top - FRAME_OUTSET,
            right: frame.right + FRAME_OUTSET,
            bottom: frame.bottom + FRAME_OUTSET,
        };
        let origin = open.origin();
        context.with_clip(shown, |context| {
            context.outline_shape(&Shape::Rect(outside), palette.accent)?;
            for wash in &washes {
                context.fill_rect(self.on_window(origin, *wash), palette.text_selection)?;
            }
            if open.text.is_empty() {
                // The hint sits on a backing of the chrome's own surface, so it
                // reads over a still of any colour.
                let at = self.on_window(origin, LogicalRect::default());
                let backing = LogicalRect { right: at.left + hint_extent.width, bottom: at.top + hint_extent.height, ..at };
                context.fill_rect(backing, palette.surface_raised)?;
                context.draw_sized_text(hint, LogicalPoint { x: at.left, y: at.top }, palette.text_secondary)?;
            }
            caret.map_or(Ok(()), |caret| context.fill_rect(caret, open.text_colour()))
        })
    }
}
