//! The panel's shape and the fills that follow it: the rounded or chamfered
//! outline, the notch's bite, the strip whose corners go square against a
//! docked bar, a part of the panel filled in its shape, and the elevation
//! drawn into the shadow window beneath Start, bitten as the panel is.

// -- Crate Imports --
use crate::config::{BarStyle, DockEdge};
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, GlassCorners, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape, ShapeAxis,
};
use crate::ui::start::account_head::BITE_GAP;

pub(in crate::ui) const PREMIUM_RADIUS: f32 = 12.0;
const CONSOLE_CUT: f32 = 12.0;
/// The console bite around the medium notch's avatar, this side: its width,
/// its height and how deep its side points are. The other sizes scale all
/// three with the avatar's side.
const BITE_AVATAR: f32 = 56.0;
const BITE_WIDTH: f32 = 64.0;
const BITE_HEIGHT: f32 = 60.0;
const BITE_POINT: f32 = 16.0;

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

/// The rounded panel in `bounds`, run on past its side `flush` against a
/// docked bar: square there where the window ends.
pub(in crate::ui) fn flush_shape(mut bounds: LogicalRect, flush: Option<DockEdge>) -> Shape {
    match flush {
        Some(DockEdge::Left) => bounds.left -= PREMIUM_RADIUS,
        Some(DockEdge::Top) => bounds.top -= PREMIUM_RADIUS,
        Some(DockEdge::Right) => bounds.right += PREMIUM_RADIUS,
        Some(DockEdge::Bottom) => bounds.bottom += PREMIUM_RADIUS,
        None => {}
    }
    Shape::RoundedRect { bounds, radius: PREMIUM_RADIUS }
}

/// The corners of the glass under such a panel.
pub(in crate::ui) fn flush_corners(flush: Option<DockEdge>) -> GlassCorners {
    let round = |sides: [DockEdge; 2]| if sides.map(Some).contains(&flush) { 0.0 } else { PREMIUM_RADIUS };
    GlassCorners {
        top_left: round([DockEdge::Top, DockEdge::Left]),
        top_right: round([DockEdge::Top, DockEdge::Right]),
        bottom_right: round([DockEdge::Bottom, DockEdge::Right]),
        bottom_left: round([DockEdge::Bottom, DockEdge::Left]),
    }
}

/// The notch's bite out of the panel's top edge, centred in `bite`'s square
/// (the avatar's side and `BITE_GAP` all round), grown by `outset` on every
/// side: a circle filling the square on premium; on console a hexagon
/// pointing left and right, as much shorter than wide as the console avatar
/// it rings, scaled with that avatar.
pub(in crate::ui) fn bite_shape(style: BarStyle, bite: LogicalRect, outset: f32) -> Shape {
    match style {
        BarStyle::Premium => Shape::RoundedRect {
            bounds: grown(bite, outset, outset),
            radius: bite.width() / 2.0 + outset,
        },
        BarStyle::Console => {
            let scale = (bite.width() - BITE_GAP * 2.0) / BITE_AVATAR;
            let across = (bite.width() - BITE_WIDTH * scale) / 2.0;
            let down = (bite.height() - BITE_HEIGHT * scale) / 2.0;
            Shape::Hexagon {
                bounds: grown(bite, outset - across, outset - down),
                point_depth: BITE_POINT * scale,
                axis: ShapeAxis::Horizontal,
            }
        }
    }
}

/// `rect` grown by `across` on its left and right and `down` on its top and
/// bottom; a negative amount shrinks it.
fn grown(rect: LogicalRect, across: f32, down: f32) -> LogicalRect {
    LogicalRect {
        left: rect.left - across,
        top: rect.top - down,
        right: rect.right + across,
        bottom: rect.bottom + down,
    }
}

/// Draw Start's elevation, the key and the ambient shadow of the panel at
/// `panel` (window-local DIPs in the shadow's window), with the notch's
/// `bite` (in the same DIPs) taken out of it when there is one. For a panel on
/// glass nothing of it stays `under` the panel, flush on that side or none.
pub fn draw_start_shadow(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    panel: LogicalRect,
    (bite, under): (Option<LogicalRect>, Option<Option<DockEdge>>),
) -> Result<(), RenderError> {
    let shapes = [panel_shape(style, panel)];
    let cuts: Vec<Shape> = bite.map(|bite| bite_shape(style, bite, 0.0)).into_iter().collect();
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
    let Some(flush) = under else {
        return Ok(());
    };
    context.cut_out(&panel_shape(style, panel))?;
    match flush {
        Some(edge) => context.cut_out(&Shape::Rect(corner_strip(panel, edge))),
        None => Ok(()),
    }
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
