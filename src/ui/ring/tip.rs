//! The aimed or focused item's full name, on a small plate under the ring, or
//! above it where the screen ends or the first ring's hub is.

// -- Crate Imports --
use super::RingStage;
use super::layout::hub_bounds;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape, TextAlignment,
    TextStyle,
};
use crate::ring::{Layout, Point};

const PADDING: f32 = 10.0;
const HEIGHT: f32 = 30.0;
/// The space between the ring and its tip.
const GAP: f32 = 10.0;
/// The space the tip keeps to the screen's sides, and to its bottom, where a
/// bar may be.
const SIDE_ROOM: f32 = 8.0;
const BOTTOM_ROOM: f32 = 48.0;

/// The tip's box for a line `text_width` DIPs wide. Under a second ring,
/// `first` is the first one's centre from this one's.
pub(super) fn tip_box(stage: &RingStage, layout: &Layout, first: Option<Point>, text_width: f32) -> LogicalRect {
    let width = (text_width.ceil() + PADDING * 2.0).min(stage.screen.width - SIDE_ROOM * 2.0);
    let ring = stage.rect(layout.extent());
    let (below, above) = (ring.bottom + GAP, ring.top - GAP - HEIGHT);
    let left = (stage.centre.x - width / 2.0)
        .min(stage.screen.width - SIDE_ROOM - width)
        .max(SIDE_ROOM)
        .round();
    let covers_first = first.is_some_and(|first| {
        let hub = hub_bounds(&RingStage { centre: stage.point(first), ..*stage });
        hub.left < left + width && left < hub.right && hub.top < below + HEIGHT && below < hub.bottom
    });
    let fits = below + HEIGHT + 6.0 < stage.screen.height - BOTTOM_ROOM;
    let top = if fits && !(covers_first && above >= SIDE_ROOM) { below } else { above.max(SIDE_ROOM) };
    LogicalRect { left, top, right: left + width, bottom: top + HEIGHT }
}

pub(super) fn draw_tip(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    stage: &RingStage,
    (layout, first): (&Layout, Option<Point>),
    line: &str,
) -> Result<(), RenderError> {
    let bounds = tip_box(stage, layout, first, context.measure_text(line, TextStyle::Body).width);
    let (shape, frame) = match style {
        BarStyle::Premium => (Shape::RoundedRect { bounds, radius: 8.0 }, palette.stroke_subtle),
        BarStyle::Console => (Shape::Rect(bounds), palette.stroke_strong),
    };
    if style == BarStyle::Premium {
        context.draw_shadow(
            &[shape],
            Shadow { offset: LogicalPoint { x: 0.0, y: 6.0 }, blur: 16.0, color: palette.shadow_key },
        )?;
    }
    context.fill_shape(&shape, Fill::Solid(palette.surface_raised))?;
    context.outline_shape(&shape, frame)?;
    let text = LogicalRect { left: bounds.left + PADDING, right: bounds.right - PADDING, ..bounds };
    context.draw_text(line, TextStyle::Body, text, palette.text_primary, TextAlignment::Center)
}
