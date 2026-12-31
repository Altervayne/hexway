//! The preview, drawn: three crops in the palette previewed (a held
//! slider's draft included), each laid out in its own coordinates and drawn
//! through a viewport, and a chip naming the ground when it is not the live
//! one. The crops stand at true size and wrap onto more lines where the room
//! is narrow; only a crop wider than the room is drawn smaller. Start:
//! the search row, an "on" chip, a plain tile and
//! an object-coloured one. Controls: a switch on, an accent button, a ticked
//! checkbox and a failed step in the critical colour, every guarded signal
//! Hexway shows. Results: a selected row with its rail, a plain row and the
//! inline confirm.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::copy;
use super::live_ground;
use crate::config::BarStyle;
use crate::render::theme::{Ground, OBJECT_COLOURS, Palette, label_colour_on};
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape, ShapeAxis,
    TextAlignment, TextStyle,
};
use crate::ui::controls::{
    BUTTON_HEIGHT, ButtonKind, ButtonState, CHECKBOX_SIDE, SWITCH_HEIGHT, SWITCH_WIDTH,
    draw_button, draw_checkbox, draw_switch,
};

/// A crop, the gap between two, and the line naming it under it.
const CROP_WIDTH: f32 = 180.0;
const CROP_HEIGHT: f32 = 152.0;
const CROP_GAP: f32 = 18.0;
/// The least room between two crops side by side.
const CROP_GAP_LEAST: f32 = 12.0;
const NAME_LINE: f32 = 24.0;
const PADDING: f32 = 12.0;

const CROPS: usize = 3;

/// How large a crop is drawn in `room`: its true size, or what fits.
fn fitted(room: f32) -> f32 {
    if room > 0.0 && room < CROP_WIDTH { room / CROP_WIDTH } else { 1.0 }
}

/// How many crops a line of `room` holds: one at the least.
fn per_line(room: f32) -> usize {
    (((room + CROP_GAP_LEAST) / (CROP_WIDTH + CROP_GAP_LEAST)).floor() as usize).clamp(1, CROPS)
}

/// Where crop `index` stands in `bounds`, its name's line not counted.
fn crop_box(bounds: LogicalRect, index: usize) -> LogicalRect {
    let (room, held) = (bounds.width(), per_line(bounds.width()));
    let factor = fitted(room);
    let (width, height) = (CROP_WIDTH * factor, CROP_HEIGHT * factor);
    let gap = CROP_GAP.min((room - held as f32 * width) / (held.max(2) - 1) as f32);
    let left = bounds.left + (index % held) as f32 * (width + gap);
    let top = bounds.top + (index / held) as f32 * (height + NAME_LINE + CROP_GAP);
    LogicalRect { left, top, right: left + width, bottom: top + height }
}

/// The preview's whole height in `room`: its lines of crops.
pub(super) fn preview_height(room: f32) -> f32 {
    let lines = CROPS.div_ceil(per_line(room)) as f32;
    lines * (CROP_HEIGHT * fitted(room) + NAME_LINE) + (lines - 1.0) * CROP_GAP
}
/// The chip naming the ground previewed: its height, and the room either
/// side of its words.
const CHIP_HEIGHT: f32 = 20.0;
const CHIP_PADDING: f32 = 10.0;

/// What draws one crop's content, in the crop's own coordinates.
type CropPainter = fn(&SettingsView, &mut RenderContext<'_>, &Palette) -> Result<(), RenderError>;

/// A rectangle in a crop's own coordinates.
fn local(left: f32, top: f32, right: f32, bottom: f32) -> LogicalRect {
    LogicalRect {
        left,
        top,
        right,
        bottom,
    }
}

/// A rounded shape, square on console.
fn plate(style: BarStyle, bounds: LogicalRect, radius: f32) -> Shape {
    match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius },
        BarStyle::Console => Shape::Rect(bounds),
    }
}

impl SettingsView {
    /// Draw the three crops in `bounds`.
    pub(super) fn draw_preview(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let crops: [(_, CropPainter); CROPS] = [
            (copy::CROP_START, SettingsView::draw_start_crop),
            (copy::CROP_CONTROLS, SettingsView::draw_controls_crop),
            (copy::CROP_RESULTS, SettingsView::draw_results_crop),
        ];
        let factor = fitted(bounds.width());
        for (index, (name, draw)) in crops.into_iter().enumerate() {
            let crop = crop_box(bounds, index);
            let frame = plate(self.style, crop, 12.0 * factor);
            context.fill_shape(&frame, Fill::Solid(palette.surface_raised))?;
            let inner = local(crop.left / factor, crop.top / factor, crop.right / factor, crop.bottom / factor);
            context.with_reduced(factor, |context| {
                context.with_viewport(inner, LogicalPoint { x: 0.0, y: 0.0 }, |context| draw(self, context, palette))
            })?;
            context.outline_shape(&frame, palette.stroke_subtle)?;
            let label = LogicalRect {
                top: crop.bottom + 4.0,
                bottom: crop.bottom + NAME_LINE,
                ..crop
            };
            context.draw_text(
                self.catalog.text(name),
                TextStyle::Caption,
                label,
                palette.text_tertiary,
                TextAlignment::Leading,
            )?;
        }
        Ok(())
    }

    /// The chip naming the ground previewed, at the end of the row's label
    /// line, while it is not the live one.
    pub(super) fn draw_preview_chip(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        label: LogicalRect,
    ) -> Result<(), RenderError> {
        let words = match self.model.colours.previewing {
            Some(ground) if ground != live_ground(&self.model) => match ground {
                Ground::Light => copy::PREVIEWING_LIGHT,
                Ground::Dark => copy::PREVIEWING_DARK,
            },
            _ => return Ok(()),
        };
        let text = self.catalog.text(words);
        let width = (context.measure_text(text, TextStyle::Caption).width + CHIP_PADDING * 2.0).ceil();
        let middle = (label.top + label.bottom) / 2.0;
        let chip = local(label.right - width, middle - CHIP_HEIGHT / 2.0, label.right, middle + CHIP_HEIGHT / 2.0);
        context.fill_shape(&plate(self.style, chip, CHIP_HEIGHT / 2.0), Fill::Solid(palette.accent))?;
        context.draw_text(text, TextStyle::Caption, chip, palette.on_accent, TextAlignment::Center)
    }

    fn draw_start_crop(&self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let search = local(PADDING, PADDING, CROP_WIDTH - PADDING, PADDING + 28.0);
        context.fill_shape(&plate(self.style, search, 8.0), Fill::Solid(palette.surface_control))?;
        let words = LogicalRect {
            left: search.left + 10.0,
            ..search
        };
        let catalog = self.catalog;
        context.draw_text(catalog.text(copy::SPECIMEN_SEARCH), TextStyle::Body, words, palette.text_tertiary, TextAlignment::Leading)?;
        let chip = local(PADDING, 50.0, PADDING + 72.0, 74.0);
        context.fill_shape(&plate(self.style, chip, 6.0), Fill::Solid(palette.accent))?;
        context.draw_text(catalog.text(copy::SPECIMEN_CHIP), TextStyle::Caption, chip, palette.on_accent, TextAlignment::Center)?;
        let tile = local(PADDING, 84.0, PADDING + 72.0, 140.0);
        context.fill_shape(&plate(self.style, tile, 8.0), Fill::Solid(palette.plate_rest))?;
        context.draw_text(catalog.text(copy::SPECIMEN_TILE), TextStyle::Caption, tile, palette.text_primary, TextAlignment::Center)?;
        let coloured = local(PADDING + 84.0, 84.0, PADDING + 156.0, 140.0);
        let teal = OBJECT_COLOURS[8].1.to_color();
        context.fill_shape(&plate(self.style, coloured, 8.0), Fill::Solid(teal))?;
        let ink = label_colour_on(teal, palette).unwrap_or(palette.text_primary);
        context.draw_text(catalog.text(copy::SPECIMEN_TILE), TextStyle::Caption, coloured, ink, TextAlignment::Center)
    }

    fn draw_controls_crop(&self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let switch = local(PADDING, 16.0, PADDING + SWITCH_WIDTH, 16.0 + SWITCH_HEIGHT);
        draw_switch(context, palette, self.style, switch, true, false)?;
        let checkbox = local(PADDING + 64.0, 18.0, PADDING + 64.0 + CHECKBOX_SIDE, 18.0 + CHECKBOX_SIDE);
        draw_checkbox(context, palette, self.style, checkbox, true, false)?;
        let done = local(PADDING, 52.0, PADDING + 88.0, 52.0 + BUTTON_HEIGHT);
        let state = ButtonState::default();
        draw_button(context, palette, self.style, done, self.catalog.text(copy::SPECIMEN_DONE), ButtonKind::Accent, state)?;
        let pip = Shape::Hexagon {
            bounds: local(PADDING, 110.0, PADDING + 12.0, 120.0),
            point_depth: 3.0,
            axis: ShapeAxis::Horizontal,
        };
        context.fill_shape(&pip, Fill::Solid(palette.status_critical))?;
        let line = local(PADDING + 20.0, 104.0, CROP_WIDTH - PADDING, 126.0);
        context.draw_text(self.catalog.text(copy::SPECIMEN_FAILED), TextStyle::Caption, line, palette.status_critical, TextAlignment::Leading)
    }

    fn draw_results_crop(&self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let catalog = self.catalog;
        let selected = local(PADDING - 4.0, PADDING, CROP_WIDTH - PADDING, PADDING + 32.0);
        context.fill_shape(&plate(self.style, selected, 6.0), Fill::Solid(palette.accent_wash_strong))?;
        context.fill_rect(local(selected.left, selected.top + 8.0, selected.left + 3.0, selected.bottom - 8.0), palette.accent)?;
        let words = |row: LogicalRect| LogicalRect {
            left: row.left + 14.0,
            ..row
        };
        context.draw_text(catalog.text(copy::SPECIMEN_SELECTED), TextStyle::Body, words(selected), palette.text_primary, TextAlignment::Leading)?;
        let plain = local(PADDING - 4.0, 50.0, CROP_WIDTH - PADDING, 82.0);
        context.draw_text(catalog.text(copy::SPECIMEN_ROW), TextStyle::Body, words(plain), palette.text_secondary, TextAlignment::Leading)?;
        let confirm = local(PADDING - 4.0, 94.0, CROP_WIDTH - PADDING, 138.0);
        let shape = plate(self.style, confirm, 6.0);
        context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
        context.outline_shape(&shape, palette.status_critical)?;
        context.draw_text(catalog.text(copy::SPECIMEN_CONFIRM), TextStyle::Caption, words(confirm), palette.text_primary, TextAlignment::Leading)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CROP_GAP, CROP_HEIGHT, CROP_WIDTH, NAME_LINE, crop_box, fitted, per_line, preview_height};
    use crate::render::LogicalRect;
    use crate::ui::settings::{SETTINGS_MINIMUM_SIZE, geometry::Regions};

    #[test]
    fn the_crops_wrap_at_true_size_inside_the_column_of_the_narrowest_window() {
        // The column, less the row's padding.
        let room = Regions::of(SETTINGS_MINIMUM_SIZE).column_width - 32.0;
        assert_eq!((per_line(room), fitted(room)), (2, 1.0));
        let bounds = LogicalRect { left: 10.0, top: 0.0, right: 10.0 + room, bottom: preview_height(room) };
        for index in 0..3 {
            let crop = crop_box(bounds, index);
            assert_eq!((crop.width(), crop.height()), (CROP_WIDTH, CROP_HEIGHT), "crop {index}");
            assert!(crop.left >= bounds.left && crop.right <= bounds.right && crop.bottom + NAME_LINE <= bounds.bottom);
        }
        assert_eq!(crop_box(bounds, 2).top, CROP_HEIGHT + NAME_LINE + CROP_GAP, "the third on its own line");
        assert_eq!((per_line(680.0), preview_height(680.0)), (3, CROP_HEIGHT + NAME_LINE));
        assert_eq!((per_line(150.0), fitted(150.0)), (1, 150.0 / CROP_WIDTH), "only a crop wider than the room");
    }
}
