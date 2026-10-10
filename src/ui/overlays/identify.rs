//! A screen's Identify plate: its number large in the accent, and its name
//! under it, on a raised plate centred in a click-through window, so the
//! person can match the numbers in Settings to the screens on the desk.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape,
    TextAlignment, TextStyle,
};

/// The plate's side, and the room around it its shadow falls in.
pub const IDENTIFY_PLATE: f32 = 280.0;
pub const IDENTIFY_MARGIN: f32 = 48.0;

/// Draw the plate for screen `number`, named `name`, filling a window
/// `IDENTIFY_PLATE` plus its margin on each side.
pub fn draw_identify(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    number: &str,
    name: &str,
) -> Result<(), RenderError> {
    let plate = LogicalRect {
        left: IDENTIFY_MARGIN,
        top: IDENTIFY_MARGIN,
        right: IDENTIFY_MARGIN + IDENTIFY_PLATE,
        bottom: IDENTIFY_MARGIN + IDENTIFY_PLATE,
    };
    match style {
        BarStyle::Premium => {
            let shape = Shape::RoundedRect {
                bounds: plate,
                radius: 12.0,
            };
            context.draw_shadow(
                &[shape],
                Shadow {
                    offset: LogicalPoint { x: 0.0, y: 12.0 },
                    blur: 32.0,
                    color: palette.shadow_key,
                },
            )?;
            context.fill_shape(
                &shape,
                Fill::VerticalGradient {
                    top: palette.raised_top,
                    bottom: palette.raised_bottom,
                },
            )?;
            context.outline_shape(&shape, palette.stroke_subtle)?;
        }
        BarStyle::Console => {
            let shape = Shape::Chamfer {
                bounds: plate,
                cut: 12.0,
            };
            context.fill_shape(&shape, Fill::Solid(palette.surface_raised))?;
            context.outline_shape(&shape, palette.stroke_strong)?;
        }
    }
    let row = |top: f32, bottom: f32| LogicalRect {
        top: plate.top + top,
        bottom: plate.top + bottom,
        ..plate
    };
    context.draw_text(
        number,
        TextStyle::Numeral,
        row(28.0, 228.0),
        palette.accent,
        TextAlignment::Center,
    )?;
    context.draw_text(
        name,
        TextStyle::Caption,
        row(236.0, 252.0),
        palette.text_secondary,
        TextAlignment::Center,
    )
}
