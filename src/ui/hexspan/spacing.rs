//! Hexspan's Spacing mark: from the pointer, four arms out to the nearest
//! edges, the run of like pixels through it each way. Its ends lie on edges
//! by what they are, so every cap has the snapped length. One label beside
//! the pointer, flipped at the screen's right and bottom edges.

// -- Crate Imports --
use super::measure_line::{MarkKit, measure_column, measure_row};
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::screen_tools::{Run, VirtualPoint};
use crate::ui::instruments::placement::{beside, kept_inside};
use crate::ui::instruments::readout::{ReadoutLines, draw_readout, readout_size};

/// How far the label sits from the pointer, and the room it keeps from the
/// screen's edges before it flips and once placed.
const LABEL_OFFSET: f32 = 16.0;
const FLIP_MARGIN: f32 = 8.0;
const LABEL_MARGIN: f32 = 6.0;

/// The arms through `at`, `across` along its row and `down` its column,
/// and their label, whose plate comes back.
pub(super) fn draw_spacing(
    context: &mut RenderContext<'_>,
    kit: MarkKit<'_>,
    (at, across, down): (VirtualPoint, Run, Run),
    lines: &ReadoutLines,
) -> Result<LogicalRect, RenderError> {
    measure_row(context, kit, (across.start, across.end), at.y, (true, true))?;
    measure_column(context, kit, at.x, (down.start, down.end), (true, true))?;
    let size = readout_size(context, lines, kit.style);
    let placed = beside(kit.space.corner(at), LABEL_OFFSET, size, kit.screen, FLIP_MARGIN);
    let origin = kept_inside(placed.origin, size, kit.screen, LABEL_MARGIN);
    draw_readout(context, (kit.palette, kit.style), lines, origin)
}
