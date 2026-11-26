//! The quiet frame a frozen screen wears: the accent at the frozen-mark
//! alpha, 2 DIP wide just inside each edge of the screen, so a still screen
//! never passes for the live one, whether or not the tool is on it. Lit, it
//! wears the accent whole.

// -- Crate Imports --
use crate::render::theme::{FROZEN_MARK_ALPHA, InstrumentPalette};
use crate::render::{Error as RenderError, LogicalRect, RenderContext};

/// The frame's width, in DIPs.
const WIDTH: f32 = 2.0;

/// Draw the frame round the whole overlay, lit or at its quiet alpha.
pub(in crate::ui) fn draw_screen_mark(
    context: &mut RenderContext<'_>,
    palette: &InstrumentPalette,
    lit: bool,
) -> Result<(), RenderError> {
    let size = context.bar_size();
    let scale = context.dpi_scale();
    let line = scale.snap(WIDTH).max(scale.device_pixel());
    let colour = if lit { palette.accent } else { palette.accent.with_alpha(FROZEN_MARK_ALPHA) };
    let (right, bottom) = (scale.snap(size.width), scale.snap(size.height));
    let sides = [
        LogicalRect { left: 0.0, top: 0.0, right, bottom: line },
        LogicalRect { left: 0.0, top: bottom - line, right, bottom },
        LogicalRect { left: 0.0, top: line, right: line, bottom: bottom - line },
        LogicalRect { left: right - line, top: line, right, bottom: bottom - line },
    ];
    for side in sides {
        context.fill_rect(side, colour)?;
    }
    Ok(())
}
