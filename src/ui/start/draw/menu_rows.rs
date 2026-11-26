//! The drawing of a context menu's and its cascade's rows, where
//! `menu_layout` places them: a separator above a row that asks for one, the
//! selected row's plate and rail (a neutral plate when it is off), the glyph
//! or check, the label, the keys at its end, a note, and the chevron of a row
//! that opens a cascade. A jump list well's header and headings draw in
//! `jump_rows`, and an item's own icon sits in the glyph's place.

// -- Crate Imports --
use super::menu_layout::{PADDING, ROW};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::glyphs::{draw_listed_glyph, glyph_edit};
use crate::ui::start::Start;
use crate::ui::start::edit::MenuRow;

/// The room a cascade's chevron takes at a row's end.
pub(super) const CHEVRON_ROOM: f32 = 20.0;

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
            if self.draw_well_row(context, palette, row, *bounds)? {
                continue;
            }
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
                draw_listed_glyph(context, glyph, glyph_box, ink, &palette.logo, self.finish())?;
            }
            self.draw_well_icon(context, row, head)?;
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
