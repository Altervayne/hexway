//! The Snip item's red dot while a recording runs: 8 DIP in the critical
//! colour, round on premium and a hexagon on console as the recording's
//! other dots, ringed 2 DIP in the panel's own colour so it reads over the
//! glyph. On an icon it sits at the cell's top-right corner, where the
//! window buttons' attention pip sits on theirs; on an action row, at its
//! end. It holds still: Start draws on change only.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::ui::instruments::record_parts::draw_dot;

/// The dot's side, and its ring's width.
const DOT: f32 = 8.0;
const RING: f32 = 2.0;
/// The dot's place in a 40 DIP icon cell, from its top-left.
const CELL_LEFT: f32 = 26.0;
const CELL_TOP: f32 = 4.0;
/// The dot's place on an action row: in from its end, down from its top.
const ROW_END: f32 = 12.0;
const ROW_TOP: f32 = 16.0;

/// The dot on the icon `cell`.
pub(super) fn cell_dot(cell: LogicalRect) -> LogicalRect {
    let (left, top) = (cell.left + CELL_LEFT, cell.top + CELL_TOP);
    LogicalRect { left, top, right: left + DOT, bottom: top + DOT }
}

/// The dot on the action `row`.
pub(super) fn row_dot(row: LogicalRect) -> LogicalRect {
    let (right, top) = (row.right - ROW_END, row.top + ROW_TOP);
    LogicalRect { left: right - DOT, top, right, bottom: top + DOT }
}

/// Draw the dot in `dot`, ringed in the panel's colour.
pub(super) fn draw_snip_dot(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    dot: LogicalRect,
) -> Result<(), RenderError> {
    draw_dot(context, style, (dot, DOT + RING * 2.0), palette.surface_base)?;
    draw_dot(context, style, (dot, DOT), palette.status_critical)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{cell_dot, row_dot};
    use crate::render::LogicalRect;

    #[test]
    fn the_dot_sits_at_the_cell_s_top_right_corner_and_at_the_row_s_end_inside_each() {
        let cell = LogicalRect { left: 12.0, top: 68.0, right: 52.0, bottom: 108.0 };
        let dot = cell_dot(cell);
        assert_eq!(dot, LogicalRect { left: 38.0, top: 72.0, right: 46.0, bottom: 80.0 });
        assert!(dot.right <= cell.right && dot.top >= cell.top);
        let row = LogicalRect { left: 12.0, top: 136.0, right: 244.0, bottom: 176.0 };
        let dot = row_dot(row);
        assert_eq!(dot, LogicalRect { left: 224.0, top: 152.0, right: 232.0, bottom: 160.0 });
        assert!((dot.top + dot.bottom) / 2.0 == (row.top + row.bottom) / 2.0, "on the row's middle");
    }
}
