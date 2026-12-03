//! A recording's border, one strip to a window: the alert red with a thin
//! dark line along its inner edge, so it reads against any page, a red one
//! included; while paused, dashes of the paused colour over the same line.
//! The strips lie just outside the recorded area, the top and bottom ones
//! across the corners; along a side at a screen edge a strip lies over the
//! area's edge, left out of captures, so none of the border is in the video.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};

/// The border's width, and its inner line's.
pub const BORDER: f32 = 3.0;
const INNER_LINE: f32 = 1.0;
/// A paused dash, and the gap after it.
const DASH: f32 = 10.0;
const DASH_GAP: f32 = 6.0;

/// Which strip of the border a window holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripSide {
    Top,
    Bottom,
    Left,
    Right,
}

/// Draw the strip of `side` filling the window, `paused` or not.
pub fn draw_record_strip(context: &mut RenderContext<'_>, palette: &Palette, side: StripSide, paused: bool) -> Result<(), RenderError> {
    let size = context.bar_size();
    let whole = LogicalRect { left: 0.0, top: 0.0, right: size.width, bottom: size.height };
    let across = matches!(side, StripSide::Top | StripSide::Bottom);
    if paused {
        let length = if across { size.width } else { size.height };
        let mut start = 0.0;
        while start < length {
            let end = (start + DASH).min(length);
            let dash = match across {
                true => LogicalRect { left: start, right: end, ..whole },
                false => LogicalRect { top: start, bottom: end, ..whole },
            };
            context.fill_rect(dash, palette.recording_paused)?;
            start = end + DASH_GAP;
        }
    } else {
        context.fill_rect(whole, palette.status_critical)?;
    }
    // The inner line turns the corners: the top and bottom strips carry it
    // a line's width past the area's sides, where the side strips' meet it.
    let reach = BORDER - INNER_LINE;
    let inner = match side {
        StripSide::Top => LogicalRect { left: reach, top: size.height - INNER_LINE, right: size.width - reach, bottom: size.height },
        StripSide::Bottom => LogicalRect { left: reach, top: 0.0, right: size.width - reach, bottom: INNER_LINE },
        StripSide::Left => LogicalRect { left: size.width - INNER_LINE, ..whole },
        StripSide::Right => LogicalRect { right: INNER_LINE, ..whole },
    };
    context.fill_rect(inner, palette.shadow_key)
}
