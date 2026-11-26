//! The crop's chrome over the canvas: the still dimmed but for the rectangle,
//! its frame and eight grips, and its size above it, all in the window's DIPs
//! and never in the image.

// -- Crate Imports --
use super::select_chrome::in_dips;
use crate::config::BarStyle;
use crate::render::theme::{InstrumentPalette, Palette};
use crate::render::{DocumentView, Error as RenderError, LogicalPoint, LogicalRect, RenderContext};
use crate::screen_tools::StillRect;
use crate::ui::instruments::dim::draw_dim;
use crate::ui::instruments::readout::{ReadoutRun, draw_readout, readout_size};
use crate::ui::instruments::selection::{draw_drawn, draw_handles};

/// The room between the size readout and the crop's top edge, in DIPs.
const READOUT_GAP: f32 = 6.0;

/// Draw the chrome for `rect`. `view` places the still in the canvas, `still`
/// and `canvas` are where they lie in the window; `size` is what the readout
/// says.
pub(super) fn draw_crop(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    (view, still, canvas): (DocumentView, LogicalRect, LogicalRect),
    (rect, size): (StillRect, (u32, u32)),
) -> Result<(), RenderError> {
    let hole = context.dpi_scale().snap_rect(in_dips(view, rect));
    // The crop lies over a still inside the editor's own window, so it keeps the window's ground.
    let palette = &InstrumentPalette::new(*palette);
    draw_dim(context, palette, still, Some(hole))?;
    draw_drawn(context, palette, hole, &[])?;
    draw_handles(context, (palette, style), hole)?;
    let size = format!("{} x {}", size.0, size.1);
    let lines = vec![vec![ReadoutRun { text: size, strong: false, ink: palette.text_primary }]];
    let above = hole.top - readout_size(context, &lines, style).height - READOUT_GAP;
    let origin = LogicalPoint { x: hole.left.max(canvas.left), y: if above >= canvas.top { above } else { hole.top + READOUT_GAP } };
    draw_readout(context, (palette, style), &lines, origin).map(|_| ())
}
