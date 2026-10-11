//! The tile and hive colours, drawn: Hexway's thirteen as hexagons, then
//! the person's own, each outlined so they read as theirs, wrapping to the
//! row's width.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::model::SettingsModel;
use crate::render::theme::{OBJECT_COLOURS, Palette, Rgb8};
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis};

/// A swatch, and the gap between two.
const SWATCH_WIDTH: f32 = 28.0;
const SWATCH_HEIGHT: f32 = 24.0;
const SWATCH_GAP: f32 = 8.0;

/// How many swatches fit on a line `room` wide.
fn per_line(room: f32) -> usize {
    (((room + SWATCH_GAP) / (SWATCH_WIDTH + SWATCH_GAP)).floor() as usize).max(1)
}

/// The swatches' whole height in `room`.
pub(super) fn swatches_height(model: &SettingsModel, room: f32) -> f32 {
    let count = OBJECT_COLOURS.len() + model.settings.look.object_colors.len();
    let lines = count.div_ceil(per_line(room)).max(1);
    lines as f32 * (SWATCH_HEIGHT + SWATCH_GAP) - SWATCH_GAP
}

impl SettingsView {
    /// Draw every object colour in `bounds`.
    pub(super) fn draw_object_colours(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let own = self
            .model
            .settings
            .look
            .object_colors
            .iter()
            .map(|colour| (Rgb8::new(colour.red, colour.green, colour.blue), true));
        let colours = OBJECT_COLOURS.iter().map(|(_, colour)| (*colour, false)).chain(own);
        let per_line = per_line(bounds.width());
        for (index, (colour, mine)) in colours.enumerate() {
            let left = bounds.left + (index % per_line) as f32 * (SWATCH_WIDTH + SWATCH_GAP);
            let top = bounds.top + (index / per_line) as f32 * (SWATCH_HEIGHT + SWATCH_GAP);
            let swatch = Shape::Hexagon {
                bounds: LogicalRect {
                    left,
                    top,
                    right: left + SWATCH_WIDTH,
                    bottom: top + SWATCH_HEIGHT,
                },
                point_depth: 7.0,
                axis: ShapeAxis::Horizontal,
            };
            context.fill_shape(&swatch, Fill::Solid(colour.to_color()))?;
            if mine {
                context.outline_shape(&swatch, palette.text_secondary)?;
            }
        }
        Ok(())
    }
}
