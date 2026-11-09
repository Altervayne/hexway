//! A screen's Identify plate: its number large in the accent, and its name
//! under it, on a raised plate centred in a click-through window, so the
//! person can match the numbers in Settings to the screens on the desk.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape,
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
    draw_number(context, number, row(28.0, 228.0), palette.accent)?;
    context.draw_text(
        name,
        TextStyle::Caption,
        row(236.0, 252.0),
        palette.text_secondary,
        TextAlignment::Center,
    )
}

/// The screen's number, its ink centred in `bounds`.
fn draw_number(
    context: &mut RenderContext<'_>,
    number: &str,
    bounds: LogicalRect,
    color: Color,
) -> Result<(), RenderError> {
    context.draw_text_ink_centred(number, TextStyle::Numeral, bounds, color)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{IDENTIFY_MARGIN, IDENTIFY_PLATE, draw_number};
    use crate::render::{Color, LogicalRect, RenderDevice};

    #[test]
    fn the_screen_number_is_centred_in_its_row() {
        let device = RenderDevice::new().expect("a render device");
        let side = (IDENTIFY_PLATE + IDENTIFY_MARGIN * 2.0) as u32;
        let top = IDENTIFY_MARGIN + 28.0;
        let row = LogicalRect {
            left: IDENTIFY_MARGIN,
            top,
            right: IDENTIFY_MARGIN + IDENTIFY_PLATE,
            bottom: IDENTIFY_MARGIN + 228.0,
        };
        let white = Color::from_rgb8(255, 255, 255);
        for number in ["1", "2"] {
            let drawn = device
                .draw_pixels(side, 96, |context| draw_number(context, number, row, white))
                .expect("drawn");
            let (mut left, mut upper, mut right, mut lower) = (u32::MAX, u32::MAX, 0, 0);
            for (index, pixel) in drawn.bytes().chunks_exact(4).enumerate() {
                if pixel[3] > 64 {
                    let (x, y) = (index as u32 % side, index as u32 / side);
                    left = left.min(x);
                    right = right.max(x);
                    upper = upper.min(y);
                    lower = lower.max(y);
                }
            }
            assert!(left < right && upper < lower, "{number} inked");
            // Twice the pixel offset of the ink's centre from the row's.
            let x = (left + right + 1) as i32 - (row.left + row.right) as i32;
            let y = (upper + lower + 1) as i32 - (row.top + row.bottom) as i32;
            eprintln!("OFFSET {number}: x2={x} y2={y}");
            assert!(x.abs() <= 2 && y.abs() <= 2, "{number} off centre by {x}, {y} (twice the pixel offset)");
        }
    }
}
