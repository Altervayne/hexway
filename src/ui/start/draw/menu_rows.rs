//! The rows of a context menu and of its cascade: each row's height (36, a
//! row with a note under its label 52), wrapped into columns side by side
//! when Start is too short for them, so every row stays reachable and a
//! column never opens with a gap; and their drawing: a separator above a
//! row that asks for one, the selected row's plate and rail (a neutral plate
//! when it is off), the glyph or check, the label, the keys at its end, a
//! note, and the chevron of a row that opens a cascade.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::glyphs::{draw_listed_glyph, glyph_edit};
use crate::ui::start::Start;
use crate::ui::start::edit::MenuRow;

pub(super) const PADDING: f32 = 4.0;
pub(super) const ROW: f32 = 36.0;
const LOCKED_ROW: f32 = 52.0;
const SEPARATOR: f32 = 9.0;
/// The room a cascade's chevron takes at a row's end.
pub(super) const CHEVRON_ROOM: f32 = 20.0;

/// Each row's gap above it and its height; `grown` adds to the one at that
/// place, as an open confirm does.
pub(super) fn row_heights(rows: &[MenuRow], grown: Option<(usize, f32)>) -> Vec<(f32, f32)> {
    rows.iter()
        .enumerate()
        .map(|(index, row)| {
            let mut height = if row.note.is_some() { LOCKED_ROW } else { ROW };
            if let Some((_, extra)) = grown.filter(|(at, _)| *at == index) {
                height += extra;
            }
            let before = if row.separated && index > 0 { SEPARATOR } else { 0.0 };
            (before, height)
        })
        .collect()
}

/// How many rows each column holds so none is taller than `room`, and the
/// tallest column's height.
pub(super) fn columns(heights: &[(f32, f32)], room: f32) -> (usize, f32) {
    let column_height = |column: &[(f32, f32)]| -> f32 {
        let gaps = column.iter().skip(1).map(|(before, _)| before).sum::<f32>();
        PADDING * 2.0 + gaps + column.iter().map(|(_, height)| height).sum::<f32>()
    };
    let tallest = |per_column: usize| heights.chunks(per_column).map(column_height).fold(0.0, f32::max);
    let mut per_column = heights.len().max(1);
    while per_column > 1 && tallest(per_column) > room {
        per_column = heights.len().div_ceil(heights.len().div_ceil(per_column) + 1);
    }
    (per_column, tallest(per_column))
}

/// Each row's box in a plate from `origin`, columns `width` apart.
pub(super) fn row_boxes(heights: &[(f32, f32)], per_column: usize, origin: (f32, f32), width: f32) -> Vec<LogicalRect> {
    let mut boxes = Vec::with_capacity(heights.len());
    for (column, stack) in heights.chunks(per_column.max(1)).enumerate() {
        let column_left = origin.0 + column as f32 * width;
        let mut y = origin.1 + PADDING;
        for (index, (before, height)) in stack.iter().enumerate() {
            y += if index > 0 { *before } else { 0.0 };
            boxes.push(LogicalRect {
                left: column_left + PADDING,
                top: y,
                right: column_left + width - PADDING,
                bottom: y + height,
            });
            y += height;
        }
    }
    boxes
}

impl Start {
    /// `rows` in `boxes` on the plate `plate`, `selected` marked; the label
    /// of the row at `question` gives way to its confirm's question.
    pub(super) fn draw_menu_rows(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (rows, boxes): (&[MenuRow], &[LogicalRect]),
        (plate, selected): (LogicalRect, Option<usize>),
        question: Option<(usize, &str)>,
    ) -> Result<(), RenderError> {
        let pixel = context.dpi_scale().device_pixel();
        for (index, (row, bounds)) in rows.iter().zip(boxes).enumerate() {
            // A column's first row takes no line above it.
            if row.separated && index > 0 && bounds.top > plate.top + PADDING {
                let line = LogicalRect {
                    left: bounds.left - PADDING + 1.0,
                    top: bounds.top - 5.0,
                    right: bounds.right + PADDING - 1.0,
                    bottom: bounds.top - 5.0 + pixel,
                };
                context.fill_rect(line, palette.stroke_subtle)?;
            }
            let head = LogicalRect {
                bottom: bounds.top + ROW,
                ..*bounds
            };
            let middle = (head.top + head.bottom) / 2.0;
            let enabled = row.action.is_some();
            if selected == Some(index) {
                let (plate_box, fill, rail_ink) = match enabled {
                    true => (head, palette.accent_wash, palette.accent),
                    false => (*bounds, palette.surface_control, palette.text_tertiary),
                };
                context.fill_shape(&self.plate_shape(plate_box, 6.0), Fill::Solid(fill))?;
                let center = (plate_box.top + plate_box.bottom) / 2.0;
                let rail = LogicalRect {
                    left: plate_box.left,
                    top: center - 8.0,
                    right: plate_box.left + 3.0,
                    bottom: center + 8.0,
                };
                context.fill_shape(&Shape::RoundedRect { bounds: rail, radius: 1.5 }, Fill::Solid(rail_ink))?;
            }
            let glyph = row.glyph.or(row.checked.then_some(&glyph_edit::CHECK));
            if let Some(glyph) = glyph {
                let glyph_box = LogicalRect {
                    left: head.left + 12.0,
                    top: middle - 8.0,
                    right: head.left + 28.0,
                    bottom: middle + 8.0,
                };
                let ink = if enabled { palette.text_secondary } else { palette.text_disabled };
                draw_listed_glyph(context, glyph, glyph_box, ink, self.finish())?;
            }
            // A row with a glyph of its own shows its check at the far end.
            if row.checked && row.glyph.is_some() {
                let check = LogicalRect {
                    left: head.right - 28.0,
                    top: middle - 8.0,
                    right: head.right - 12.0,
                    bottom: middle + 8.0,
                };
                context.stroke_glyph(&glyph_edit::CHECK, check, palette.accent, self.finish())?;
            }
            if row.opens_cascade() {
                let chevron = LogicalRect {
                    left: head.right - CHEVRON_ROOM,
                    top: middle - 6.0,
                    right: head.right - 8.0,
                    bottom: middle + 6.0,
                };
                context.stroke_glyph(&glyph_edit::CHEVRON_RIGHT, chevron, palette.text_secondary, self.finish())?;
            }
            let label = LogicalRect {
                left: head.left + 40.0,
                ..head
            };
            let text = match question {
                Some((at, question)) if at == index => question,
                _ => row.label.as_str(),
            };
            let text_color = if enabled { palette.text_primary } else { palette.text_disabled };
            context.draw_text(text, TextStyle::Body, label, text_color, TextAlignment::Leading)?;
            if let Some(chord) = &row.chord {
                let keys = LogicalRect {
                    right: head.right - 12.0,
                    ..label
                };
                context.draw_text(chord, TextStyle::Caption, keys, palette.text_tertiary, TextAlignment::Trailing)?;
            }
            if let Some(note) = &row.note {
                let note_box = LogicalRect {
                    left: head.left + 40.0,
                    top: head.bottom - 4.0,
                    right: head.right - 8.0,
                    bottom: head.bottom + 14.0,
                };
                context.draw_text(note, TextStyle::Caption, note_box, palette.text_tertiary, TextAlignment::Leading)?;
            }
        }
        Ok(())
    }
}
