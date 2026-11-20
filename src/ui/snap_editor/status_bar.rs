//! The status bar: the still's size in pixels at the left, and at the right
//! the zoom, out and in cells of 24 round a 52 wide percentage and a Fit
//! word. A window opens with the still at 100 percent when it fits its canvas
//! with 24 DIPs round it, else at Fit, which never passes 100.

// -- Crate Imports --
use super::EditorView;
use super::draw::rule_ink;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{DpiScale, Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::centred_box;
use crate::ui::copy::{EDITOR_FIT, EDITOR_SIZE};
use crate::ui::glyphs::editor_glyphs::MINUS;
use crate::ui::glyphs::glyph_edit::PLUS;

const INSET: f32 = 16.0;
const CELL: f32 = 24.0;
const ZOOM_WIDTH: f32 = 52.0;
const CELL_GLYPH: f32 = 16.0;
const GAP: f32 = 2.0;
const FIT_LEAD: f32 = 4.0;
const FIT_PADDING: f32 = 6.0;
/// The room kept round a still at Fit.
const FIT_ROOM: f32 = 24.0;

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

/// The zoom, in whole percent, a still of `still` pixels taken at `dpi` shows
/// at in `canvas`: 100 when it fits with 24 DIPs round it, else the fit.
pub fn open_zoom_percent(canvas: LogicalRect, still: (u32, u32), dpi: u32) -> u32 {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let across = scale.physical_to_logical(still.0 as i32).max(1.0);
    let down = scale.physical_to_logical(still.1 as i32).max(1.0);
    let fit = ((canvas.width() - FIT_ROOM * 2.0) / across).min((canvas.height() - FIT_ROOM * 2.0) / down).min(1.0);
    ((fit * 100.0).round().max(1.0)) as u32
}

impl EditorView {
    /// Draw the status bar in `status`, over its canvas `canvas`.
    pub(super) fn draw_status(
        &self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        (status, canvas): (LogicalRect, LogicalRect),
    ) -> Result<(), RenderError> {
        let scale = context.dpi_scale();
        let top = scale.snap(status.top);
        context.fill_rect(LogicalRect { top, bottom: top + scale.device_pixel(), ..status }, rule_ink(palette, style))?;
        let (width, height) = (self.still.0.to_string(), self.still.1.to_string());
        let size = catalog.fill(EDITOR_SIZE, [&width, &height]);
        let text = LogicalRect { left: INSET, right: status.right / 2.0, ..status };
        context.draw_text(&size, TextStyle::Caption, text, palette.text_secondary, TextAlignment::Leading)?;
        let fit_word = catalog.text(EDITOR_FIT);
        let fit_width = context.measure_text(fit_word, TextStyle::Caption).width;
        let boxes = zoom_boxes(status, fit_width);
        let finish = if style == BarStyle::Console { GlyphFinish::Square } else { GlyphFinish::Round };
        context.stroke_glyph(&MINUS, centred_box(boxes.out, CELL_GLYPH), palette.text_secondary, finish)?;
        context.stroke_glyph(&PLUS, centred_box(boxes.into, CELL_GLYPH), palette.text_secondary, finish)?;
        let percent = format!("{}%", open_zoom_percent(canvas, self.still, self.dpi));
        context.draw_text(&percent, TextStyle::Caption, boxes.level, palette.text_primary, TextAlignment::Center)?;
        context.draw_text(fit_word, TextStyle::Caption, boxes.fit, palette.text_secondary, TextAlignment::Center)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{open_zoom_percent, zoom_boxes};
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

    #[test]
    fn a_still_that_fits_opens_at_100_and_a_larger_one_at_fit_never_past_100() {
        let canvas = LogicalRect { left: 53.0, top: 85.0, right: 954.0, bottom: 640.0 - 32.0 };
        assert_eq!(open_zoom_percent(canvas, (800, 450), 96), 100);
        assert_eq!(open_zoom_percent(canvas, (100, 50), 96), 100, "a small still is never enlarged");
        let large = LogicalRect { left: 53.0, top: 85.0, right: 1888.0, bottom: 1008.0 - 32.0 };
        assert_eq!(open_zoom_percent(large, (1920, 1080), 96), 78, "(891 - 48) / 1080, the height being the tighter");
        assert_eq!(open_zoom_percent(canvas, (1200, 675), 144), 100, "the 150 percent screen's still is 800 x 450 DIPs");
    }
}
