//! The switch: a 40 x 20 track with a thumb, the accent when on. Console
//! draws the track as a hexagon and the thumbs square. Disabled is its own
//! colour set, never a wash over the control.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis};

pub(in crate::ui) const SWITCH_WIDTH: f32 = 40.0;
pub(in crate::ui) const SWITCH_HEIGHT: f32 = 20.0;

/// Draw a switch at `bounds` (40 x 20).
pub(in crate::ui) fn draw_switch(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    bounds: LogicalRect,
    on: bool,
    disabled: bool,
) -> Result<(), RenderError> {
    let track = match style {
        BarStyle::Premium => Shape::RoundedRect {
            bounds,
            radius: SWITCH_HEIGHT / 2.0,
        },
        BarStyle::Console => Shape::Hexagon {
            bounds,
            point_depth: 6.0,
            axis: ShapeAxis::Horizontal,
        },
    };
    let (fill, outline, thumb_colour) = match (on, disabled) {
        (true, false) => (palette.accent, palette.accent, palette.on_accent),
        (false, false) => (
            palette.meter_track,
            palette.stroke_strong,
            palette.text_secondary,
        ),
        (true, true) => (
            palette.stroke_strong,
            palette.stroke_strong,
            palette.surface_raised,
        ),
        (false, true) => (
            palette.surface_control,
            palette.stroke_subtle,
            palette.text_disabled,
        ),
    };
    context.fill_shape(&track, Fill::Solid(fill))?;
    context.outline_shape(&track, outline)?;
    let side = if on { 14.0 } else { 12.0 };
    let left = if on {
        bounds.right - 3.0 - side
    } else {
        bounds.left + 4.0
    };
    let top = bounds.top + (SWITCH_HEIGHT - side) / 2.0;
    let thumb = LogicalRect {
        left,
        top,
        right: left + side,
        bottom: top + side,
    };
    let thumb = match style {
        BarStyle::Premium => Shape::RoundedRect {
            bounds: thumb,
            radius: side / 2.0,
        },
        BarStyle::Console => Shape::Rect(thumb),
    };
    context.fill_shape(&thumb, Fill::Solid(thumb_colour))
}
