//! The halo hairline every mark over a frozen screen is drawn with: a one
//! device pixel core in the mark's colour between two one device pixel
//! flanks of `surface_base` at the halo alpha, so the core reads on dark
//! content and the flanks on light. A border keeps only its outer flank, so
//! nothing it frames is covered.

// -- Crate Imports --
use super::frame_space::FrameSpace;
use crate::render::theme::{HALO_ALPHA, InstrumentPalette};
use crate::render::{Color, Error as RenderError, RenderContext};

/// Which flanks a hairline keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Flanks {
    Both,
    /// Only the one above a row, or left of a column.
    Before,
    /// Only the one below a row, or right of a column.
    After,
}

/// A level hairline on desktop row `y`, from column `left` to `right`, both
/// included.
pub(in crate::ui) fn halo_row(
    context: &mut RenderContext<'_>,
    (space, palette): (FrameSpace, &InstrumentPalette),
    (left, right): (i32, i32),
    y: i32,
    (core, flanks): (Color, Flanks),
) -> Result<(), RenderError> {
    let halo = palette.surface_base.with_alpha(HALO_ALPHA);
    if flanks != Flanks::After {
        context.fill_rect(space.rect(left, y - 1, right + 1, y), halo)?;
    }
    if flanks != Flanks::Before {
        context.fill_rect(space.rect(left, y + 1, right + 1, y + 2), halo)?;
    }
    context.fill_rect(space.rect(left, y, right + 1, y + 1), core)
}

/// An upright hairline on desktop column `x`, from row `top` to `bottom`,
/// both included.
pub(in crate::ui) fn halo_column(
    context: &mut RenderContext<'_>,
    (space, palette): (FrameSpace, &InstrumentPalette),
    x: i32,
    (top, bottom): (i32, i32),
    (core, flanks): (Color, Flanks),
) -> Result<(), RenderError> {
    let halo = palette.surface_base.with_alpha(HALO_ALPHA);
    if flanks != Flanks::After {
        context.fill_rect(space.rect(x - 1, top, x, bottom + 1), halo)?;
    }
    if flanks != Flanks::Before {
        context.fill_rect(space.rect(x + 1, top, x + 2, bottom + 1), halo)?;
    }
    context.fill_rect(space.rect(x, top, x + 1, bottom + 1), core)
}
