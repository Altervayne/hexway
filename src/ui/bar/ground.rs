//! The ground a whole bar stands on: a docked strip across its band, or the
//! dock's plate, cut at two corners on console. Every ground of either goes through `draw_ground`,
//! so a look with a material of its own adds its arm here and nowhere else.
//! Shadows and the lines that belong to one form are the form's own.

// -- Crate Imports --
use super::dock::dock_shape;
use super::on_glass::draw_glass_dock;
use super::spec::BarLook;
use crate::config::BarStyle;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext};

/// The outline of a ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum GroundShape {
    /// The band's whole rectangle.
    Strip,
    /// The dock's plate, `radius` being its corners' where they are round.
    Plate { radius: f32 },
}

/// Draw the ground over `bounds` in the bar's look.
pub(super) fn draw_ground(
    context: &mut RenderContext<'_>,
    bounds: LogicalRect,
    shape: GroundShape,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    if let (Some(glass), GroundShape::Plate { radius }) = (look.glass, shape) {
        return draw_glass_dock(context, (bounds, radius), glass);
    }
    let GroundShape::Plate { radius } = shape else {
        return match look.spec.aesthetic {
            BarStyle::Premium | BarStyle::Console => context.fill_rect(bounds, palette.surface_base),
        };
    };
    let plate = dock_shape(bounds, radius, look.spec.is_console());
    match look.spec.aesthetic {
        BarStyle::Premium => {
            context.fill_shape(&plate, Fill::VerticalGradient { top: palette.raised_top, bottom: palette.raised_bottom })?;
            context.outline_shape(&plate, palette.stroke_subtle)?;
            // One pixel of light just inside the top border, between the
            // corner arcs.
            let pixel = context.dpi_scale().device_pixel();
            let lip = LogicalRect {
                left: bounds.left + radius,
                top: bounds.top + pixel,
                right: bounds.right - radius,
                bottom: bounds.top + pixel * 2.0,
            };
            context.fill_rect(lip, palette.glass_lip)
        }
        BarStyle::Console => {
            context.fill_shape(&plate, Fill::Solid(palette.surface_raised))?;
            context.outline_shape(&plate, palette.stroke_strong)
        }
    }
}
