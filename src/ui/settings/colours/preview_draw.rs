//! The preview, drawn: three crops in the palette previewed (a held
//! slider's draft included), each laid out in its own coordinates and drawn
//! through a viewport, and a chip naming the ground when it is not the live
//! one. Start: the search row, an "on" chip, a plain tile and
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
const NAME_LINE: f32 = 24.0;
const PADDING: f32 = 12.0;

/// The preview's whole height.
pub(super) const PREVIEW_HEIGHT: f32 = CROP_HEIGHT + NAME_LINE;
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
        let crops: [(_, CropPainter); 3] = [
            (copy::CROP_START, SettingsView::draw_start_crop),
            (copy::CROP_CONTROLS, SettingsView::draw_controls_crop),
            (copy::CROP_RESULTS, SettingsView::draw_results_crop),
        ];
        for (index, (name, draw)) in crops.into_iter().enumerate() {
            let left = bounds.left + index as f32 * (CROP_WIDTH + CROP_GAP);
            let crop = LogicalRect {
                left,
                top: bounds.top,
                right: left + CROP_WIDTH,
                bottom: bounds.top + CROP_HEIGHT,
            };
            let frame = plate(self.style, crop, 12.0);
            context.fill_shape(&frame, Fill::Solid(palette.surface_raised))?;
            context.with_viewport(crop, LogicalPoint { x: 0.0, y: 0.0 }, |context| {
                draw(self, context, palette)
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
