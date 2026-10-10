//! The ghost Move bar shows where the bar will go while it is dragged: a
//! translucent plate the bar's size on the edge it would land on, framed in
//! the accent so it reads as a place, not a second bar.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape};

/// How much of the desktop shows through the plate, and the frame's width.
const PLATE_ALPHA: f32 = 0.55;
const FRAME: f32 = 2.0;

/// Draw the ghost filling its window.
pub fn draw_bar_ghost(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
) -> Result<(), RenderError> {
    let size = context.bar_size();
    let inset = FRAME / 2.0;
    let bounds = LogicalRect {
        left: inset,
        top: inset,
        right: size.width - inset,
        bottom: size.height - inset,
    };
    let plate = match style {
        BarStyle::Premium => Shape::RoundedRect {
            bounds,
            radius: 6.0,
        },
        BarStyle::Console => Shape::Rect(bounds),
    };
    context.fill_shape(
        &plate,
        Fill::Solid(palette.surface_base.with_alpha(PLATE_ALPHA)),
    )?;
    context.stroke_shape(&plate, FRAME, palette.accent)
}
