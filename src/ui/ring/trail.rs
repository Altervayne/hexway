//! The way back under a second ring: the first ring's hub, where it was, and a
//! dashed trail from it to the ring in use.

// -- Crate Imports --
use super::RingStage;
use super::plate::draw_first_hub;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalPoint, RenderContext};
use crate::ring::Point;

/// How much of the first hub is left.
const LEFT: f32 = 0.6;
const WIDTH: f32 = 2.0;
/// The length of a dash, and from one dash to the next.
const DASH: f32 = 3.0;
const PITCH: f32 = 9.0;

/// The dashes from `from` to `to`.
pub(super) fn trail(from: LogicalPoint, to: LogicalPoint) -> Vec<(LogicalPoint, LogicalPoint)> {
    let length = (to.x - from.x).hypot(to.y - from.y);
    let at = |along: f32| LogicalPoint {
        x: from.x + (to.x - from.x) * along / length,
        y: from.y + (to.y - from.y) * along / length,
    };
    (0..(length / PITCH).ceil() as usize)
        .map(|index| index as f32 * PITCH)
        .map(|start| (at(start), at((start + DASH).min(length))))
        .collect()
}

/// Draw the first ring's hub, `first` from this ring's centre, and the trail.
pub(super) fn draw_way_back(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    stage: &RingStage,
    first: Point,
) -> Result<(), RenderError> {
    let centre = stage.point(first);
    for (from, to) in trail(centre, stage.centre) {
        context.draw_line(from, to, WIDTH, palette.accent)?;
    }
    draw_first_hub(context, palette, style, &RingStage { centre, ..*stage }, LEFT)
}
