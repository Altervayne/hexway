//! The swatch beside a colour answer: a rounded square in the colour, over a
//! small checkerboard when the colour is not opaque, so its alpha shows.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape};

/// The two greys of the checkerboard.
pub(in crate::ui) const CHECKER_LIGHT: Color = Color::from_rgb8(0xF2, 0xF2, 0xF2);
pub(in crate::ui) const CHECKER_DARK: Color = Color::from_rgb8(0xB8, 0xB8, 0xB8);

/// Draw `colour` (red, green, blue, alpha) in `bounds`, outlined. The
/// checkerboard is three by three squares with the dark ones on the edges'
/// middles, so none reaches a rounded corner.
pub(super) fn draw_answer_swatch(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    bounds: LogicalRect,
    colour: (u8, u8, u8, u8),
) -> Result<(), RenderError> {
    let (red, green, blue, alpha) = colour;
    let shape = Shape::RoundedRect { bounds, radius: 6.0 };
    if alpha < 255 {
        context.fill_shape(&shape, Fill::Solid(CHECKER_LIGHT))?;
        let cell = (bounds.right - bounds.left) / 3.0;
        for (column, row) in [(1.0, 0.0), (0.0, 1.0), (2.0, 1.0), (1.0, 2.0)] {
            let (left, top) = (bounds.left + column * cell, bounds.top + row * cell);
            let square = LogicalRect { left, top, right: left + cell, bottom: top + cell };
            context.fill_shape(&Shape::Rect(square), Fill::Solid(CHECKER_DARK))?;
        }
    }
    let fill = Color::from_rgb8(red, green, blue).with_alpha(f32::from(alpha) / 255.0);
    context.fill_shape(&shape, Fill::Solid(fill))?;
    context.outline_shape(&shape, palette.stroke_strong)
}
