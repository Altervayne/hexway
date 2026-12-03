//! The panel's shape and the fills that follow it: the rounded or chamfered
//! outline, the notch's bite, the strip whose corners go square against a
//! docked bar, a part of the panel filled in its shape, and the elevation
//! drawn into the shadow window beneath Start, bitten as the panel is.

// -- Crate Imports --
use crate::config::{BarStyle, DockEdge};
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape, ShapeAxis,
};

pub(in crate::ui) const PREMIUM_RADIUS: f32 = 12.0;
const CONSOLE_CUT: f32 = 12.0;
/// The console bite: how deep its side points are, and how much it is cut
/// off its square at the top and the bottom.
const BITE_POINT: f32 = 16.0;
const BITE_TRIM: f32 = 2.0;

/// The panel's shape in `bounds`.
pub(in crate::ui) fn panel_shape(style: BarStyle, bounds: LogicalRect) -> Shape {
    match style {
        BarStyle::Premium => Shape::RoundedRect {
            bounds,
            radius: PREMIUM_RADIUS,
        },
        BarStyle::Console => Shape::Chamfer {
            bounds,
            cut: CONSOLE_CUT,
        },
    }
}

/// The strip along `edge` as deep as the corner radius.
pub(in crate::ui) fn corner_strip(bounds: LogicalRect, edge: DockEdge) -> LogicalRect {
    match edge {
        DockEdge::Bottom => LogicalRect {
            top: bounds.bottom - PREMIUM_RADIUS,
            ..bounds
        },
        DockEdge::Top => LogicalRect {
            bottom: bounds.top + PREMIUM_RADIUS,
            ..bounds
        },
        DockEdge::Left => LogicalRect {
            right: bounds.left + PREMIUM_RADIUS,
            ..bounds
        },
        DockEdge::Right => LogicalRect {
            left: bounds.right - PREMIUM_RADIUS,
            ..bounds
        },
    }
}

/// The notch's bite out of the panel's top edge, in `bite`'s square: a
/// circle on premium; on console a hexagon pointing left and right, as much
/// shorter than wide as the console avatar it rings.
pub(in crate::ui) fn bite_shape(style: BarStyle, bite: LogicalRect) -> Shape {
    match style {
        BarStyle::Premium => Shape::RoundedRect {
            bounds: bite,
            radius: bite.width() / 2.0,
        },
        BarStyle::Console => Shape::Hexagon {
            bounds: LogicalRect {
                top: bite.top + BITE_TRIM,
                bottom: bite.bottom - BITE_TRIM,
                ..bite
            },
            point_depth: BITE_POINT,
            axis: ShapeAxis::Horizontal,
        },
    }
}

/// Draw Start's elevation, the key and the ambient shadow of the panel at
/// `panel` (window-local DIPs in the shadow's window), with the notch's
/// `bite` (in the same DIPs) taken out of it when there is one.
pub fn draw_start_shadow(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    panel: LogicalRect,
    bite: Option<LogicalRect>,
) -> Result<(), RenderError> {
    let shapes = [panel_shape(style, panel)];
    let cuts: Vec<Shape> = bite.map(|bite| bite_shape(style, bite)).into_iter().collect();
    for (offset, blur, color) in [
        (12.0, 32.0, palette.shadow_key),
        (2.0, 6.0, palette.shadow_ambient),
    ] {
        context.draw_shadow_with_cuts(
            &shapes,
            &cuts,
            Shadow {
                offset: LogicalPoint { x: 0.0, y: offset },
                blur,
                color,
            },
        )?;
    }
    Ok(())
}

/// Fill the part of the panel inside `part` with `color`, following the
/// panel's shape: its rounded or cut corners, square on the flush side.
pub(super) fn fill_panel_part(
    context: &mut RenderContext<'_>,
    style: BarStyle,
    flush_edge: Option<DockEdge>,
    panel: LogicalRect,
    part: LogicalRect,
    color: Color,
) -> Result<(), RenderError> {
    context.with_clip(part, |context| {
        context.fill_shape(&panel_shape(style, panel), Fill::Solid(color))?;
        match (style, flush_edge) {
            (BarStyle::Premium, Some(edge)) => context
                .with_clip(corner_strip(panel, edge), |context| {
                    context.fill_rect(panel, color)
                }),
            _ => Ok(()),
        }
    })
}
