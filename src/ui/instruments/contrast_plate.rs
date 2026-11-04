//! The contrast plate under every readout and hint over a frozen screen:
//! `surface_base` at the plate alpha, so its text reads over white and over
//! black alike. Rounded in premium; chamfered in console, with a
//! `stroke_strong` hairline round it.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::{PLATE_ALPHA, Palette};
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape};

/// The plate's corner radius in premium and its cut in console.
const RADIUS: f32 = 4.0;

/// Draw a plate filling `bounds`.
pub(in crate::ui) fn draw_contrast_plate(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    bounds: LogicalRect,
) -> Result<(), RenderError> {
    let plate = match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius: RADIUS },
        BarStyle::Console => Shape::Chamfer { bounds, cut: RADIUS },
    };
    context.fill_shape(&plate, Fill::Solid(palette.surface_base.with_alpha(PLATE_ALPHA)))?;
    match style {
        BarStyle::Premium => Ok(()),
        BarStyle::Console => context.outline_shape(&plate, palette.stroke_strong),
    }
}
