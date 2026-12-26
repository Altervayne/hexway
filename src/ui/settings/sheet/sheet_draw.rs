//! Drawing the info sheets: an info button, quiet at rest, on a plate under
//! the pointer, orange on a wash while its sheet is open; and the open sheet,
//! a recessed panel darker than its card, its keycaps joined by "+" and what
//! they do beside them, its statements under them. The panel holds no
//! targets: Tab passes from the button to the row's control.

// -- Crate Imports --
use super::SheetOwner;
use super::sheet_layout::{CHORD_LINE, PLUS_GAP, SHEET_PADDING, SheetLayout, TEXT_LINE, TITLE_LINE};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::controls::{draw_focus_ring, draw_keycap};
use crate::ui::glyphs::glyph_settings;
use crate::ui::settings::SettingsView;
use crate::ui::settings::content_draw::shifted;
use crate::ui::settings::target::Target;

/// The info button's cell, the gap before it, the room both take after a
/// label, and how far its pointer target reaches past it.
const INFO_CELL: f32 = 24.0;
pub(in crate::ui) const INFO_GAP: f32 = 4.0;
const INFO_ROOM: f32 = INFO_GAP + INFO_CELL;
const INFO_REACH: f32 = 2.0;

/// The info button's cell after a label `width` wide drawn in `label_box`,
/// centred on its line; the label gives up room for it, ending in an ellipsis
/// short of it when it must.
pub(in crate::ui) fn info_cell(label_box: LogicalRect, width: f32) -> LogicalRect {
    let label = width.ceil().min(label_box.width() - INFO_ROOM);
    let left = label_box.left + label + INFO_GAP;
    let center = (label_box.top + label_box.bottom) / 2.0;
    LogicalRect {
        left,
        top: center - INFO_CELL / 2.0,
        right: left + INFO_CELL,
        bottom: center + INFO_CELL / 2.0,
    }
}

impl SettingsView {
    /// Draw the info button in `cell` for the sheet `owner` opens.
    pub(in crate::ui) fn draw_info(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        cell: LogicalRect,
        owner: SheetOwner,
    ) -> Result<(), RenderError> {
        let target = Target::Info(owner);
        let open = self.sheet == Some(owner);
        let hovered = self.hover == Some(target);
        let (plate, ink) = match (open, hovered) {
            (true, _) => (Some(palette.accent_wash), palette.written.accent),
            (false, true) => (Some(palette.surface_control), palette.text_primary),
            (false, false) => (None, palette.text_tertiary),
        };
        if let Some(fill) = plate {
            context.fill_shape(&self.plate(cell, 6.0), Fill::Solid(fill))?;
        }
        let glyph = LogicalRect {
            left: cell.left + 4.0,
            top: cell.top + 4.0,
            right: cell.right - 4.0,
            bottom: cell.bottom - 4.0,
        };
        context.stroke_glyph(&glyph_settings::INFO, glyph, ink, self.finish())?;
        if self.shows_focus(target) {
            draw_focus_ring(context, palette, self.style, cell, 6.0)?;
        }
        let reach = LogicalRect {
            left: cell.left - INFO_REACH,
            top: cell.top - INFO_REACH,
            right: cell.right + INFO_REACH,
            bottom: cell.bottom + INFO_REACH,
        };
        self.hits.push((reach, target));
        Ok(())
    }

    /// Draw the open sheet `sheet`, moved down by `by`.
    pub(in crate::ui) fn draw_sheet(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        sheet: &SheetLayout,
        by: f32,
    ) -> Result<(), RenderError> {
        // Each edge on a whole device pixel, so the outline is one crisp pixel.
        let scale = context.dpi_scale();
        let laid = shifted(sheet.bounds, by);
        let bounds = LogicalRect {
            left: scale.snap(laid.left),
            top: scale.snap(laid.top),
            right: scale.snap(laid.right),
            bottom: scale.snap(laid.bottom),
        };
        let panel = match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius: 6.0 },
            BarStyle::Console => Shape::Chamfer { bounds, cut: 6.0 },
        };
        context.fill_shape(&panel, Fill::Solid(palette.surface_base))?;
        context.outline_shape(&panel, palette.stroke_subtle)?;
        let left = bounds.left + SHEET_PADDING;
        let right = bounds.right - SHEET_PADDING;
        let line_box = |top: f32, from: f32, height: f32| LogicalRect {
            left: from,
            top,
            right,
            bottom: top + height,
        };
        let title = line_box(bounds.top + SHEET_PADDING, left, TITLE_LINE);
        context.draw_text(&sheet.title, TextStyle::BodyStrong, title, palette.text_primary, TextAlignment::Leading)?;
        for row in &sheet.rows {
            let top = bounds.top + row.top;
            let (from, ink, first) = if row.caps.is_empty() {
                (left, palette.text_secondary, top)
            } else {
                let center = top + CHORD_LINE / 2.0;
                self.draw_chord(context, palette, &row.caps, (left, center))?;
                let first = center - (row.lines.len() as f32 * TEXT_LINE) / 2.0;
                (left + sheet.keys_width, palette.text_primary, first)
            };
            for (index, line) in row.lines.iter().enumerate() {
                let line_top = first + index as f32 * TEXT_LINE;
                context.draw_text(line, TextStyle::Caption, line_box(line_top, from, TEXT_LINE), ink, TextAlignment::Leading)?;
            }
        }
        Ok(())
    }

    /// Keycaps from `left`, centred on `center`, a "+" between each two.
    fn draw_chord(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        caps: &[String],
        (mut left, center): (f32, f32),
    ) -> Result<(), RenderError> {
        let plus = context.measure_text("+", TextStyle::Caption).width;
        for (index, cap) in caps.iter().enumerate() {
            if index > 0 {
                let mark = LogicalRect {
                    left: left + PLUS_GAP,
                    top: center - TEXT_LINE / 2.0,
                    right: left + PLUS_GAP + plus,
                    bottom: center + TEXT_LINE / 2.0,
                };
                context.draw_text("+", TextStyle::Caption, mark, palette.text_tertiary, TextAlignment::Center)?;
                left = mark.right + PLUS_GAP;
            }
            left = draw_keycap(context, palette, self.style, cap, left, center, false)?.right;
        }
        Ok(())
    }
}
