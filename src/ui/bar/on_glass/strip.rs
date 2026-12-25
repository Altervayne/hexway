//! A docked strip on glass: its tint, thinned on a lens where nothing is
//! written, the light at its head and the line along its inner edge.

// -- Crate Imports --
use crate::config::DockEdge;
use crate::render::theme::GlassBar;
use crate::render::{Color, Error as RenderError, LogicalRect, RenderContext, Shape, ShapeAxis};
use crate::ui::bar::layout::BarLayout;
use crate::ui::bar::metrics::RESERVE_HALF;
use crate::ui::bar::spec::BarLook;

/// Where the light at the head of a bar has gone, of the height.
const STRIP_WASH: f32 = 0.70;
/// The least room between two things written that the lens thins in, how far
/// it takes to thin at most, and what it keeps at each end.
const LEAST_RUN: f32 = 90.0;
const LONGEST_RAMP: f32 = 240.0;
const KEPT: f32 = 6.0;

/// A docked strip over `bounds`, `layout` saying where something is written
/// on it, and the line along its inner edge.
pub(in crate::ui::bar) fn draw_glass_strip(
    context: &mut RenderContext<'_>,
    bounds: LogicalRect,
    layout: &BarLayout,
    look: &BarLook<'_>,
    glass: &GlassBar,
) -> Result<(), RenderError> {
    let strip = Shape::Rect(bounds);
    let edge = look.spec.edge;
    match glass.thin.filter(|_| edge.is_horizontal()) {
        Some(thin) => {
            let runs = clear_runs(layout, bounds, look.spec.reserved_middle);
            context.fill_shape_through(&strip, ShapeAxis::Horizontal, &thinned(&runs, bounds, glass.tint, thin))?;
        }
        None => context.fill_rect(bounds, glass.tint)?,
    }
    if edge.is_horizontal() {
        let clear = glass.sheen.with_alpha(0.0);
        context.fill_shape_through(&strip, ShapeAxis::Vertical, &[(0.0, glass.sheen), (STRIP_WASH, clear), (1.0, clear)])?;
    }
    let width = context.dpi_scale().device_pixel().max(glass.finish.line_width);
    let (line, axis) = match edge {
        DockEdge::Bottom => (LogicalRect { bottom: bounds.top + width, ..bounds }, ShapeAxis::Horizontal),
        DockEdge::Top => (LogicalRect { top: bounds.bottom - width, ..bounds }, ShapeAxis::Horizontal),
        DockEdge::Left => (LogicalRect { left: bounds.right - width, ..bounds }, ShapeAxis::Vertical),
        DockEdge::Right => (LogicalRect { right: bounds.left + width, ..bounds }, ShapeAxis::Vertical),
    };
    let [ends, middle] = glass.finish.line;
    context.fill_shape_through(&Shape::Rect(line), axis, &[(0.0, ends), (0.5, middle), (1.0, ends)])
}

/// The stretches of a strip across `bounds` with nothing written on them,
/// long enough to thin: the middle too is written on when `reserved`.
pub(super) fn clear_runs(layout: &BarLayout, bounds: LogicalRect, reserved: bool) -> Vec<(f32, f32)> {
    let middle = (bounds.left + bounds.right) / 2.0;
    let mut written: Vec<(f32, f32)> = layout.elements.iter().map(|element| (element.visual.left, element.visual.right)).collect();
    written.extend(reserved.then_some((middle - RESERVE_HALF, middle + RESERVE_HALF)));
    written.sort_by(|one, other| one.0.total_cmp(&other.0));
    let mut runs = Vec::new();
    let mut end: Option<f32> = None;
    for (left, right) in written {
        runs.extend(end.filter(|end| left - end >= LEAST_RUN).map(|end| (end, left)));
        end = Some(end.map_or(right, |end| end.max(right)));
    }
    runs
}

/// The lens's tint along a strip: `full`, and `thin` in the middle of each
/// run.
pub(super) fn thinned(runs: &[(f32, f32)], bounds: LogicalRect, full: Color, thin: Color) -> Vec<(f32, Color)> {
    let along = |x: f32| (x - bounds.left) / bounds.width().max(1.0);
    let mut stops = vec![(0.0, full)];
    for (left, right) in runs {
        let ramp = LONGEST_RAMP.min((right - left) / 2.0);
        stops.extend([(along(left + KEPT), full), (along(left + ramp), thin), (along(right - ramp), thin), (along(right - KEPT), full)]);
    }
    stops.push((1.0, full));
    stops
}
