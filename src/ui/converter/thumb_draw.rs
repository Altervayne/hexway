//! Drawing a scroll thumb of the rail's list or the picker's, and the two
//! controls it answers with: the grip, the thumb widened to its left, and the
//! track beside the list, which a press pages. The thumb draws in a stronger
//! ink while the pointer rests on it or holds it.

// -- Crate Imports --
use super::thumb::{GRIP_REACH, ScrollList, thumb_span};
use super::window::{ConverterTarget, Scene};
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape};

/// Where a thumb is drawn: the horizontal span of the drawn thumb and its corner.
#[derive(Clone, Copy, Debug)]
pub(super) struct ThumbLook {
    pub(super) left: f32,
    pub(super) right: f32,
    pub(super) radius: f32,
}

/// Draw the thumb of `list` beside `track`, the list's visible height, scrolled
/// `scroll` of `limit`. Returns what answers: the grip first, then the track.
/// Nothing is drawn or answered while the list does not overflow.
pub(super) fn draw_thumb(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    list: ScrollList,
    (track, scroll, limit): (LogicalRect, f32, f32),
    look: ThumbLook,
) -> Result<Vec<(LogicalRect, ConverterTarget)>, RenderError> {
    let Some((offset, length)) = thumb_span(track.height(), scroll, limit) else {
        return Ok(Vec::new());
    };
    let palette = scene.palette;
    let top = track.top + offset;
    let thumb = LogicalRect { left: look.left, top, right: look.right, bottom: top + length };
    let (hovered, pressed) = scene.is_hot(ConverterTarget::Thumb(list));
    let ink = if hovered || pressed { palette.text_tertiary } else { palette.stroke_strong };
    context.fill_shape(&Shape::RoundedRect { bounds: thumb, radius: look.radius }, Fill::Solid(ink))?;
    let grip = LogicalRect { left: thumb.left - GRIP_REACH, ..thumb };
    let strip = LogicalRect { left: grip.left, top: track.top, right: thumb.right, bottom: track.bottom };
    Ok(vec![(grip, ConverterTarget::Thumb(list)), (strip, ConverterTarget::Track(list))])
}
