//! A recording's countdown in the middle of its area, on a window of its
//! own that every click passes through and captures leave out: the seconds
//! left in the alert red on a dark plate, a circle, a hexagon in the console
//! style; two digits take a smaller size so they stay inside it.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment, TextStyle};

/// The face's side.
pub const FACE_SIDE: f32 = 220.0;
/// How much of the plate's colour covers the page under it.
const PLATE_OPACITY: f32 = 0.62;

/// Draw the face filling the window, saying `seconds`.
pub fn draw_countdown_face(context: &mut RenderContext<'_>, (palette, style): (&Palette, BarStyle), seconds: u32) -> Result<(), RenderError> {
    let size = context.bar_size();
    let bounds = LogicalRect { left: 0.0, top: 0.0, right: size.width, bottom: size.height };
    let plate = match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius: size.width.min(size.height) / 2.0 },
        BarStyle::Console => Shape::Hexagon { bounds, point_depth: size.width / 4.0, axis: ShapeAxis::Horizontal },
    };
    context.fill_shape(&plate, Fill::Solid(palette.surface_base.with_alpha(PLATE_OPACITY)))?;
    let style = if seconds > 9 { TextStyle::CountdownLong } else { TextStyle::Countdown };
    context.draw_text(&seconds.to_string(), style, bounds, palette.status_critical, TextAlignment::Center)
}
