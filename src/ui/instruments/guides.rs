//! The guide along a content edge a drawn side caught: an accent hairline
//! on the halo, running the edge's own length and 12 DIP past each end, so
//! the person sees what the side snapped to, not only that it did.

// -- Crate Imports --
use super::frame_space::FrameSpace;
use super::halo_line::{Flanks, halo_column, halo_row};
use crate::render::theme::InstrumentPalette;
use crate::render::{Error as RenderError, RenderContext};
use crate::screen_tools::Axis;

/// How far past each end of its edge a guide runs, in DIPs.
const OVERRUN: f32 = 12.0;

/// A content edge as a guide draws it: the axis it splits (`Horizontal`
/// for an edge between two columns), the line of desktop pixels it lies on,
/// and the first and last pixel along it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct Guide {
    pub(in crate::ui) axis: Axis,
    pub(in crate::ui) at: i32,
    pub(in crate::ui) run: (i32, i32),
}

/// Draw `guide` on the overlay at `space`.
pub(in crate::ui) fn draw_guide(
    context: &mut RenderContext<'_>,
    (space, palette): (FrameSpace, &InstrumentPalette),
    guide: Guide,
) -> Result<(), RenderError> {
    let overrun = space.pixels_of(OVERRUN);
    let (start, end) = (guide.run.0 - overrun, guide.run.1 + overrun);
    match guide.axis {
        Axis::Horizontal => halo_column(context, (space, palette), guide.at, (start, end), (palette.accent, Flanks::Both)),
        Axis::Vertical => halo_row(context, (space, palette), (start, end), guide.at, (palette.accent, Flanks::Both)),
    }
}
