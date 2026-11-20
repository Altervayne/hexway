//! The status bar: the still's size in pixels at the left, and at the right
//! the zoom, out and in cells of 24 round a 52 wide percentage, which opens
//! the zoom menu, and a Fit word. The percentage is the view's zoom: a window
//! opens with the still at 100 percent when it fits its canvas with 24 DIPs
//! round it, else at Fit, which never passes 100.

// -- Crate Imports --
use super::EditorView;
use super::draw::rule_ink;
use super::target::EditorTarget;
use super::tools::MarkNote;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{centred_box, control_plate};
use crate::ui::copy::{EDITOR_FIT, EDITOR_NO_MORE_MARKS, EDITOR_NO_MORE_STEPS, EDITOR_SIZE};
use crate::ui::glyphs::editor_glyphs::MINUS;
use crate::ui::glyphs::glyph_edit::PLUS;

const INSET: f32 = 16.0;
/// The room between the still's size and a line after it.
const NOTE_LEAD: f32 = 16.0;
const CELL: f32 = 24.0;
const ZOOM_WIDTH: f32 = 52.0;
const CELL_GLYPH: f32 = 16.0;
const GAP: f32 = 2.0;
const FIT_LEAD: f32 = 4.0;
const FIT_PADDING: f32 = 6.0;

/// Where the zoom's parts sit in the status bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomBoxes {
    pub out: LogicalRect,
    pub level: LogicalRect,
    pub into: LogicalRect,
    pub fit: LogicalRect,
}

/// The zoom's parts in `status`, the Fit word `fit_width` across, ending at
/// the right inset.
pub fn zoom_boxes(status: LogicalRect, fit_width: f32) -> ZoomBoxes {
    let middle = (status.top + status.bottom) / 2.0;
    let rect = |left: f32, width: f32| LogicalRect { left, top: middle - CELL / 2.0, right: left + width, bottom: middle + CELL / 2.0 };
    let fit_box = fit_width.ceil() + FIT_PADDING * 2.0;
    let fit = rect(status.right - INSET - fit_box, fit_box);
    let into = rect(fit.left - FIT_LEAD - GAP - CELL, CELL);
    let level = rect(into.left - GAP - ZOOM_WIDTH, ZOOM_WIDTH);
    let out = rect(level.left - GAP - CELL, CELL);
    ZoomBoxes { out, level, into, fit }
}

impl EditorView {
    /// Draw the status bar in `status`, recording the zoom's cells, and say
    /// where they sit.
    pub(super) fn draw_status(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        status: LogicalRect,
    ) -> Result<ZoomBoxes, RenderError> {
        let scale = context.dpi_scale();
        let top = scale.snap(status.top);
        context.fill_rect(LogicalRect { top, bottom: top + scale.device_pixel(), ..status }, rule_ink(palette, style))?;
        let (width, height) = (self.still.0.to_string(), self.still.1.to_string());
        let size = catalog.fill(EDITOR_SIZE, [&width, &height]);
        let text = LogicalRect { left: INSET, right: status.right / 2.0, ..status };
        context.draw_text(&size, TextStyle::Caption, text, palette.text_secondary, TextAlignment::Leading)?;
        if let Some(note) = self.note {
            let words = catalog.text(if note == MarkNote::NoMoreMarks { EDITOR_NO_MORE_MARKS } else { EDITOR_NO_MORE_STEPS });
            let left = INSET + context.measure_text(&size, TextStyle::Caption).width.ceil() + NOTE_LEAD;
            let place = LogicalRect { left, right: status.right / 2.0, ..status };
            context.draw_text(words, TextStyle::Caption, place, palette.status_critical, TextAlignment::Leading)?;
        }
        let fit_word = catalog.text(EDITOR_FIT);
        let fit_width = context.measure_text(fit_word, TextStyle::Caption).width;
        let boxes = zoom_boxes(status, fit_width);
        let cells = [
            (boxes.out, EditorTarget::ZoomOut),
            (boxes.level, EditorTarget::ZoomMenu),
            (boxes.into, EditorTarget::ZoomIn),
            (boxes.fit, EditorTarget::ZoomFit),
        ];
        let mut inks = [palette.text_secondary, palette.text_primary, palette.text_secondary, palette.text_secondary];
        for (index, (cell, target)) in cells.into_iter().enumerate() {
            let (hovered, pressed) = self.is_hot(target);
            if pressed || hovered || (target == EditorTarget::ZoomMenu && self.zoom_menu_open) {
                let fill = if pressed { palette.surface_pressed } else { palette.surface_control };
                context.fill_shape(&control_plate(style, cell, 4.0), Fill::Solid(fill))?;
                inks[index] = palette.text_primary;
            }
            self.hits.push((cell, target));
        }
        let finish = if style == BarStyle::Console { GlyphFinish::Square } else { GlyphFinish::Round };
        context.stroke_glyph(&MINUS, centred_box(boxes.out, CELL_GLYPH), inks[0], finish)?;
        context.stroke_glyph(&PLUS, centred_box(boxes.into, CELL_GLYPH), inks[2], finish)?;
        let percent = format!("{}%", self.zoom.percent());
        context.draw_text(&percent, TextStyle::Caption, boxes.level, inks[1], TextAlignment::Center)?;
        context.draw_text(fit_word, TextStyle::Caption, boxes.fit, inks[3], TextAlignment::Center)?;
        Ok(boxes)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::zoom_boxes;
    use crate::render::LogicalRect;

    #[test]
    fn the_zoom_cluster_ends_16_in_from_the_right_with_its_cells_of_24_and_52() {
        let status = LogicalRect { left: 0.0, top: 608.0, right: 1000.0, bottom: 640.0 };
        let boxes = zoom_boxes(status, 14.0);
        assert_eq!(boxes.fit.right, 984.0);
        assert_eq!((boxes.out.width(), boxes.level.width(), boxes.into.width()), (24.0, 52.0, 24.0));
        assert_eq!(boxes.level.left - boxes.out.right, 2.0);
        assert_eq!((boxes.out.top, boxes.out.bottom), (612.0, 636.0), "24 tall, centred on the bar");
    }
}
