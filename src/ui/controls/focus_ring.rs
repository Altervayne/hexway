//! The keyboard focus around a control: a 2 DIP accent ring 3 outside it, or
//! the console's corner brackets.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, Shape};

/// Draw the focus around `bounds`, whose own corners are `radius` round.
pub(in crate::ui) fn draw_focus_ring(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    bounds: LogicalRect,
    radius: f32,
) -> Result<(), RenderError> {
    let ring = LogicalRect {
        left: bounds.left - 3.0,
        top: bounds.top - 3.0,
        right: bounds.right + 3.0,
        bottom: bounds.bottom + 3.0,
    };
    match style {
        BarStyle::Premium => context.stroke_shape(
            &Shape::RoundedRect {
                bounds: ring,
                radius: radius + 3.0,
            },
            2.0,
            palette.accent,
        ),
        BarStyle::Console => {
            let arm = 10.0;
            let corners = [
                (ring.left, ring.top, 1.0, 1.0),
                (ring.right, ring.top, -1.0, 1.0),
                (ring.left, ring.bottom, 1.0, -1.0),
                (ring.right, ring.bottom, -1.0, -1.0),
            ];
            for (x, y, across, down) in corners {
                let horizontal = LogicalRect {
                    left: x.min(x + across * arm),
                    top: y.min(y + down * 2.0),
                    right: x.max(x + across * arm),
                    bottom: y.max(y + down * 2.0),
                };
                let vertical = LogicalRect {
                    left: x.min(x + across * 2.0),
                    top: y.min(y + down * arm),
                    right: x.max(x + across * 2.0),
                    bottom: y.max(y + down * arm),
                };
                context.fill_rect(horizontal, palette.accent)?;
                context.fill_rect(vertical, palette.accent)?;
            }
            Ok(())
        }
    }
}
