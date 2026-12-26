//! Drawing the bar's containers: the docked strip and its inner-edge line
//! (strong while the strip floats over windows, popped out, in place of a
//! shadow that would need a margin taking clicks off what lies under), the
//! console group plates, the islands (premium glass or flat console, textured
//! for console telemetry), their elevation, and the hairline separators.
//! Island shadows fall toward the screen edge, where the band has room for
//! them; the fringe toward the work area is cropped at the band.

// -- Crate Imports --

use super::ground::{GroundShape, draw_ground};
use super::layout::{BarLayout, Container, ContainerKind, IslandShape};
use super::metrics::{GROUP_PLATE_CUT, ISLAND_POINT_DEPTH, ISLAND_RADIUS};
use super::on_glass::{draw_glass_island, draw_glass_strip, draw_float, glass_outlines};
use super::spec::BarLook;
use crate::config::DockEdge;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape, ShapeAxis,
};

/// The console telemetry island's dot pitch, and how far the dots keep from
/// its points and from its long sides.
const TEXTURE_PITCH: f32 = 8.0;
/// Each dot sits this far into its pitch cell, from the island's corner.
const TEXTURE_DOT_OFFSET: f32 = 3.0;
const TEXTURE_POINT_CLEARANCE: f32 = 16.0;
const TEXTURE_SIDE_CLEARANCE: f32 = 1.0;
const TEXTURE_DOT: f32 = 1.0;
/// The strength of the primary text on the dock's separators.
const DOCK_SEPARATOR_ALPHA: f32 = 0.26;

/// An island's outline.
pub(super) fn island_shape(bounds: LogicalRect, shape: IslandShape) -> Shape {
    match shape {
        IslandShape::Round => Shape::RoundedRect {
            bounds,
            radius: ISLAND_RADIUS,
        },
        IslandShape::Hexagon => Shape::Hexagon {
            bounds,
            point_depth: ISLAND_POINT_DEPTH,
            axis: ShapeAxis::Horizontal,
        },
        IslandShape::VerticalHexagon => Shape::Hexagon {
            bounds,
            point_depth: ISLAND_POINT_DEPTH,
            axis: ShapeAxis::Vertical,
        },
    }
}

/// A shadow offset `distance` toward the screen edge.
pub(super) fn toward_screen_edge(edge: DockEdge, distance: f32) -> LogicalPoint {
    match edge {
        DockEdge::Bottom => LogicalPoint {
            x: 0.0,
            y: distance,
        },
        DockEdge::Top => LogicalPoint {
            x: 0.0,
            y: -distance,
        },
        DockEdge::Left => LogicalPoint {
            x: -distance,
            y: 0.0,
        },
        DockEdge::Right => LogicalPoint {
            x: distance,
            y: 0.0,
        },
    }
}

/// The islands' elevation: a key shadow and an ambient edge on premium, a
/// tighter ambient shadow on console. Drawn before anything else, and under
/// any clips open, so a preview of the bar casts it inside its own.
pub(super) fn draw_elevation(
    context: &mut RenderContext<'_>,
    layout: &BarLayout,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let floats = layout.dock_floats();
    if floats <= 0.0 {
        return Ok(());
    }
    let islands = |round: bool| -> Vec<Shape> {
        layout
            .containers
            .iter()
            .filter_map(|container| match container.kind {
                ContainerKind::Island { shape, .. } if (shape == IslandShape::Round) == round => {
                    Some(island_shape(container.bounds, shape))
                }
                ContainerKind::DockPlate(dock) if round != look.spec.is_console() => {
                    Some(dock.shape(container.bounds, look.spec.is_console()))
                }
                _ => None,
            })
            .collect()
    };
    let palette = look.palette;
    let edge = look.spec.edge;
    let shadow = |distance: f32, blur: f32, color: Color| Shadow {
        offset: toward_screen_edge(edge, distance),
        blur,
        color: color.with_alpha(color.alpha * floats),
    };
    let (round, pointed) = (islands(true), islands(false));
    if look.spec.is_console() {
        return context.draw_shadow_in_clips(&pointed, shadow(1.0, 3.0, palette.shadow_ambient));
    }
    // Round glass takes a soft key and a crisp ambient edge; a hexagon takes a
    // tighter key alone.
    match look.glass.filter(|_| look.spec.is_dock()) {
        Some(glass) => draw_float(context, &round, glass, floats)?,
        None => {
            context.draw_shadow_in_clips(&round, shadow(2.0, 8.0, palette.shadow_key))?;
            context.draw_shadow_in_clips(&round, shadow(0.0, 1.0, palette.shadow_ambient))?;
        }
    }
    context.draw_shadow_in_clips(&pointed, shadow(2.0, 4.0, palette.shadow_key))?;
    // Glass lets its own shadow through: it falls beside the plate alone.
    let see_through = look.glass.into_iter().flat_map(|_| glass_outlines(layout));
    see_through.into_iter().try_for_each(|outline| context.cut_out(&outline))
}

pub(super) fn draw_containers(
    context: &mut RenderContext<'_>,
    layout: &BarLayout,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    for container in &layout.containers {
        match container.kind {
            ContainerKind::Strip if look.ground_lent => {}
            ContainerKind::Strip => match look.glass {
                Some(glass) => draw_glass_strip(context, container.bounds, layout, look, glass)?,
                None => draw_strip(context, container, look)?,
            },
            ContainerKind::GroupPlate => {
                let plate = Shape::Chamfer {
                    bounds: container.bounds,
                    cut: GROUP_PLATE_CUT,
                };
                context.fill_shape(&plate, Fill::Solid(look.palette.surface_raised))?;
                context.outline_shape(&plate, look.palette.stroke_subtle)?;
            }
            ContainerKind::Island { shape, textured } => {
                draw_island(context, container.bounds, shape, textured, look)?;
            }
            ContainerKind::DockPlate(dock) => {
                draw_ground(context, container.bounds, GroundShape::Plate(dock), look)?;
            }
        }
    }
    Ok(())
}

/// The strip, and its one-pixel line on the edge that faces the desktop.
fn draw_strip(
    context: &mut RenderContext<'_>,
    container: &Container,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    let bounds = container.bounds;
    draw_ground(context, bounds, GroundShape::Strip, look)?;
    let pixel = context.dpi_scale().device_pixel();
    let line = match look.spec.edge {
        DockEdge::Bottom => LogicalRect {
            bottom: bounds.top + pixel,
            ..bounds
        },
        DockEdge::Top => LogicalRect {
            top: bounds.bottom - pixel,
            ..bounds
        },
        DockEdge::Left => LogicalRect {
            left: bounds.right - pixel,
            ..bounds
        },
        DockEdge::Right => LogicalRect {
            right: bounds.left + pixel,
            ..bounds
        },
    };
    let color = if look.spec.is_console() || look.floating {
        palette.stroke_strong
    } else {
        palette.stroke_subtle
    };
    context.fill_rect(line, color)
}

fn draw_island(
    context: &mut RenderContext<'_>,
    bounds: LogicalRect,
    shape: IslandShape,
    textured: bool,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    if let Some(glass) = look.glass.filter(|_| shape == IslandShape::Round) {
        return draw_glass_island(context, bounds, glass);
    }
    let palette = look.palette;
    let outline = island_shape(bounds, shape);
    if look.spec.is_console() {
        context.fill_shape(&outline, Fill::Solid(palette.surface_raised))?;
        if textured {
            draw_texture(context, bounds, palette)?;
        }
        return context.outline_shape(&outline, palette.stroke_strong);
    }
    context.fill_shape(
        &outline,
        Fill::VerticalGradient {
            top: palette.raised_top,
            bottom: palette.raised_bottom,
        },
    )?;
    context.outline_shape(&outline, palette.stroke_subtle)?;
    if shape == IslandShape::Round {
        // The glass lip: one pixel of light just inside the top border,
        // between the corner arcs.
        let pixel = context.dpi_scale().device_pixel();
        context.fill_rect(
            LogicalRect {
                left: bounds.left + ISLAND_RADIUS,
                top: bounds.top + pixel,
                right: bounds.right - ISLAND_RADIUS,
                bottom: bounds.top + pixel * 2.0,
            },
            palette.glass_lip,
        )?;
    }
    Ok(())
}

/// Faint dots on an 8 DIP pitch over the island's rectangular body, kept clear
/// of the slanted points so none crosses an edge.
fn draw_texture(
    context: &mut RenderContext<'_>,
    bounds: LogicalRect,
    palette: &Palette,
) -> Result<(), RenderError> {
    let mut x = bounds.left + TEXTURE_DOT_OFFSET;
    while x + TEXTURE_DOT <= bounds.right - TEXTURE_POINT_CLEARANCE {
        if x < bounds.left + TEXTURE_POINT_CLEARANCE {
            x += TEXTURE_PITCH;
            continue;
        }
        let mut y = bounds.top + TEXTURE_DOT_OFFSET;
        while y + TEXTURE_DOT <= bounds.bottom - TEXTURE_SIDE_CLEARANCE {
            context.fill_rect(
                LogicalRect {
                    left: x,
                    top: y,
                    right: x + TEXTURE_DOT,
                    bottom: y + TEXTURE_DOT,
                },
                palette.texture_dot,
            )?;
            y += TEXTURE_PITCH;
        }
        x += TEXTURE_PITCH;
    }
    Ok(())
}

/// One device pixel thick, centred on each separator's point; on the dock
/// in its marks' ink, faint.
pub(super) fn draw_separators(
    context: &mut RenderContext<'_>,
    layout: &BarLayout,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    let color = if look.spec.is_dock() { palette.text_primary.with_alpha(DOCK_SEPARATOR_ALPHA) } else { palette.stroke_subtle };
    let pixel = context.dpi_scale().device_pixel();
    for separator in &layout.separators {
        let (half_width, half_height) = match separator.direction {
            ShapeAxis::Vertical => (pixel / 2.0, separator.length / 2.0),
            ShapeAxis::Horizontal => (separator.length / 2.0, pixel / 2.0),
        };
        let center = separator.center;
        context.fill_rect(
            LogicalRect {
                left: center.x - half_width,
                top: center.y - half_height,
                right: center.x + half_width,
                bottom: center.y + half_height,
            },
            color,
        )?;
    }
    Ok(())
}
