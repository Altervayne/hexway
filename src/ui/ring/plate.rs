//! The ring's plates, the cells and the hub: hexagons, rounded on Premium and
//! sharp on Console. Every plate is filled by `plate_fill`, so a look with
//! another material changes that one function.

// -- Crate Imports --
use super::RingStage;
use super::layout::{dashes, hub_bounds, outline_points};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis,
};
use crate::ring::CELL_CORNER;

/// The hub's corner, smaller than a cell's.
const HUB_CORNER: f32 = 6.0;
/// The length of an empty cell's dashes and gaps.
const DASH: f32 = 4.0;
const FOCUS_WIDTH: f32 = 2.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlateState {
    Rest,
    /// Aimed and ready to run.
    Lit,
    /// Cannot be picked.
    Off { aimed: bool },
    Empty,
}

/// A colour at `alpha` of its own.
pub(super) fn faded(color: Color, alpha: f32) -> Color {
    color.with_alpha(color.alpha * alpha)
}

fn hexagon(style: BarStyle, bounds: LogicalRect, axis: ShapeAxis, corner: f32) -> Shape {
    let point_depth = match axis {
        ShapeAxis::Horizontal => bounds.width() / 4.0,
        ShapeAxis::Vertical => bounds.height() / 4.0,
    };
    match style {
        BarStyle::Premium => Shape::RoundedHexagon { bounds, point_depth, axis, corner },
        BarStyle::Console => Shape::Hexagon { bounds, point_depth, axis },
    }
}

pub(super) fn cell_shape(style: BarStyle, bounds: LogicalRect, size: f32) -> Shape {
    hexagon(style, bounds, ShapeAxis::Vertical, CELL_CORNER as f32 * size)
}

pub(super) fn hub_shape(style: BarStyle, stage: &RingStage) -> Shape {
    hexagon(style, hub_bounds(stage), ShapeAxis::Horizontal, HUB_CORNER * stage.size)
}

pub(super) fn plate_fill(style: BarStyle, palette: &Palette, state: PlateState, alpha: f32) -> Fill {
    let solid = |color: Color| Fill::Solid(faded(color, alpha));
    match (state, style) {
        (PlateState::Lit, _) => solid(palette.accent),
        (PlateState::Off { .. } | PlateState::Empty, _) => solid(palette.surface_base),
        (PlateState::Rest, BarStyle::Premium) => Fill::VerticalGradient {
            top: faded(palette.raised_top, alpha),
            bottom: faded(palette.raised_bottom, alpha),
        },
        (PlateState::Rest, BarStyle::Console) => solid(palette.surface_raised),
    }
}

/// The hairline round a resting plate.
fn frame(style: BarStyle, palette: &Palette) -> Color {
    match style {
        BarStyle::Premium => palette.stroke_subtle,
        BarStyle::Console => palette.stroke_strong,
    }
}

pub(super) fn draw_cell(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    (bounds, size): (LogicalRect, f32),
    state: PlateState,
    alpha: f32,
) -> Result<(), RenderError> {
    let shape = cell_shape(style, bounds, size);
    context.fill_shape(&shape, plate_fill(style, palette, state, alpha))?;
    match state {
        PlateState::Rest => context.outline_shape(&shape, faded(frame(style, palette), alpha)),
        PlateState::Lit => context.outline_shape(&shape, faded(palette.accent, alpha)),
        PlateState::Off { aimed: false } => context.outline_shape(&shape, faded(frame(style, palette), alpha)),
        PlateState::Off { aimed: true } => {
            context.stroke_shape(&shape, 2.0, faded(frame(style, palette), alpha))?;
            context.stroke_shape(&shape, 1.5, faded(palette.text_secondary, alpha))
        }
        PlateState::Empty => {
            let corner = match style {
                BarStyle::Premium => CELL_CORNER as f32 * size,
                BarStyle::Console => 0.0,
            };
            for (from, to) in dashes(&outline_points(bounds, corner), DASH) {
                context.draw_line(from, to, 1.0, faded(palette.stroke_strong, alpha))?;
            }
            Ok(())
        }
    }
}

/// The keyboard's focus: an outline in the text colour, so it never reads as
/// the accent of an aim.
pub(super) fn draw_focus(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    (bounds, size): (LogicalRect, f32),
) -> Result<(), RenderError> {
    context.stroke_shape(&cell_shape(style, bounds, size), FOCUS_WIDTH, palette.text_primary)
}

/// The first ring's hub under a second ring, at `alpha` of a hub's colours.
pub(super) fn draw_first_hub(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    stage: &RingStage,
    alpha: f32,
) -> Result<(), RenderError> {
    let shape = hub_shape(style, stage);
    context.fill_shape(&shape, Fill::Solid(faded(palette.surface_base, alpha)))?;
    context.outline_shape(&shape, faded(palette.stroke_strong, alpha))
}

/// The hub, the dead zone: framed in the text colour while it is aimed.
pub(super) fn draw_hub(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    stage: &RingStage,
    cancel: bool,
) -> Result<(), RenderError> {
    let shape = hub_shape(style, stage);
    context.fill_shape(&shape, Fill::Solid(palette.surface_base))?;
    if cancel {
        context.stroke_shape(&shape, 2.0, palette.text_primary)
    } else {
        context.outline_shape(&shape, palette.stroke_strong)
    }
}
