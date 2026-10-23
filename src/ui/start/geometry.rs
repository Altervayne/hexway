//! Start's geometry, in DIPs on the 4 DIP grid. The frame is the grid
//! column, 600 wide, beside the side panel, 256 wide, on the side the person
//! chose. Down the column: the search row, the page header, as many rows of
//! the grid as the frame's height holds, and the page bar; the side panel
//! runs the frame's full height. The frame's height is the chrome plus whole
//! rows, so the grid never ends mid-cell, and the frame never changes size
//! between Home and Results.

// -- Crate Imports --
use super::Start;
use super::flow::{CELL, PITCH};
use crate::config::{GRID_ROWS, PanelSide};
use crate::render::{LogicalRect, LogicalSize};

/// Start's frame at its most rows.
pub const START_SIZE: LogicalSize = LogicalSize {
    width: COLUMN_WIDTH + SIDE_WIDTH,
    height: CHROME_HEIGHT + GRID_ROWS as f32 * PITCH,
};

/// The grid column: the search, the header, the grid and the page bar.
pub(super) const COLUMN_WIDTH: f32 = 600.0;
/// The side panel: five cells of the grid's own pitch inside.
pub(super) const SIDE_WIDTH: f32 = 256.0;
pub(super) const SIDE_INSET: f32 = 16.0;
pub(super) const SEARCH_HEIGHT: f32 = 56.0;
pub(super) const HEADER_TOP: f32 = 64.0;
pub(super) const HEADER_HEIGHT: f32 = 40.0;
pub(super) const BODY_TOP: f32 = 104.0;
/// The frame's height besides its rows: the search, the gap under it, the
/// header and the page bar, less the gap the last row leaves.
const CHROME_HEIGHT: f32 = 152.0;
/// How far the page draws past the grid's foot: a tab panel's well, its
/// grip and the focus rings around the last row. It ends where the page bar
/// begins.
pub(super) const PAGE_BLEED: f32 = 8.0;
/// The page bar under the grid: the page dots and the lines said there.
pub(super) const BAR_HEIGHT: f32 = 48.0;
/// The results viewport's padding above its first line.
pub(super) const RESULTS_PADDING: f32 = 8.0;

/// Start's size with `rows` rows of the grid.
pub fn start_size(rows: u32) -> LogicalSize {
    LogicalSize {
        height: CHROME_HEIGHT + rows as f32 * PITCH,
        ..START_SIZE
    }
}

/// How many whole rows of the grid a frame `height` DIPs tall holds, from
/// none up: more than the grid has when it is taller than Start ever is.
pub fn rows_within(height: f32) -> u32 {
    ((height - CHROME_HEIGHT) / PITCH).floor().max(0.0) as u32
}

/// Where each part of Start sits for a size and a side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct StartGeometry {
    /// The whole frame.
    pub(super) frame: LogicalRect,
    /// The grid column, the frame's full height.
    pub(super) column: LogicalRect,
    /// The side panel, the frame's full height.
    pub(super) side: LogicalRect,
    /// The page bar: the column's foot.
    pub(super) bar: LogicalRect,
    /// The grid's area: its cells start at its top-left.
    pub(super) body: LogicalRect,
    pub(super) results: LogicalRect,
    /// The rows of the grid shown, from 1 to the grid's.
    pub(super) rows: u32,
}

impl StartGeometry {
    pub(super) fn of(size: LogicalSize, side: PanelSide) -> StartGeometry {
        let frame = LogicalRect {
            left: 0.0,
            top: 0.0,
            right: size.width,
            bottom: size.height,
        };
        let (column_left, side_left) = match side {
            PanelSide::Left => (SIDE_WIDTH, 0.0),
            PanelSide::Right => (0.0, COLUMN_WIDTH),
        };
        let column = LogicalRect {
            left: column_left,
            right: column_left + COLUMN_WIDTH,
            ..frame
        };
        let rows = rows_within(size.height).clamp(1, GRID_ROWS);
        let bar_top = (size.height - BAR_HEIGHT).max(BODY_TOP);
        let grid_bottom = BODY_TOP + rows as f32 * PITCH - (PITCH - CELL);
        StartGeometry {
            frame,
            column,
            side: LogicalRect {
                left: side_left,
                right: side_left + SIDE_WIDTH,
                ..frame
            },
            bar: LogicalRect {
                top: bar_top,
                ..column
            },
            body: LogicalRect {
                left: column.left + SIDE_INSET,
                top: BODY_TOP,
                right: column.right - SIDE_INSET,
                bottom: grid_bottom.min(bar_top - PAGE_BLEED).max(BODY_TOP),
            },
            results: LogicalRect {
                top: SEARCH_HEIGHT,
                bottom: bar_top,
                ..column
            },
            rows,
        }
    }
}

impl Start {
    /// Where each part of Start sits now.
    pub(super) fn geometry(&self) -> StartGeometry {
        StartGeometry::of(self.size, self.side)
    }

    /// The grid rows this open shows.
    pub fn shown_rows(&self) -> u32 {
        self.geometry().rows
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BAR_HEIGHT, PAGE_BLEED, START_SIZE, StartGeometry, rows_within, start_size};
    use crate::config::PanelSide;
    use crate::render::LogicalSize;

    #[test]
    fn the_frame_is_the_chrome_and_its_rows_856_wide() {
        assert_eq!((START_SIZE.width, START_SIZE.height), (856.0, 728.0));
        for rows in 6..=12 {
            let size = start_size(rows);
            assert_eq!(size.height, 152.0 + 48.0 * rows as f32);
            assert_eq!(rows_within(size.height), rows);
            let geometry = StartGeometry::of(size, PanelSide::Right);
            assert_eq!(geometry.rows, rows);
            assert_eq!(geometry.body.height(), 48.0 * rows as f32 - 8.0);
            assert_eq!(geometry.body.bottom + PAGE_BLEED, geometry.bar.top, "the page ends where the bar begins");
            assert_eq!(geometry.bar.height(), BAR_HEIGHT);
            assert_eq!(geometry.results.height(), 48.0 * rows as f32 + 48.0);
        }
    }

    #[test]
    fn the_column_and_the_panel_trade_sides_and_keep_their_widths() {
        let right = StartGeometry::of(START_SIZE, PanelSide::Right);
        assert_eq!((right.column.left, right.column.right), (0.0, 600.0));
        assert_eq!((right.side.left, right.side.right), (600.0, 856.0));
        assert_eq!((right.body.left, right.body.right), (16.0, 584.0));
        let left = StartGeometry::of(START_SIZE, PanelSide::Left);
        assert_eq!((left.side.left, left.side.right), (0.0, 256.0));
        assert_eq!((left.column.left, left.column.right), (256.0, 856.0));
        assert_eq!((left.body.left, left.body.right), (272.0, 840.0));
        assert_eq!(left.side.height(), 728.0, "the panel runs the frame's full height");
    }

    #[test]
    fn a_short_frame_keeps_its_chrome_and_never_cuts_a_row() {
        let size = LogicalSize { height: 500.0, ..START_SIZE };
        let geometry = StartGeometry::of(size, PanelSide::Right);
        assert_eq!(geometry.rows, 7);
        assert_eq!(geometry.bar.top, 452.0);
        assert!(geometry.body.bottom + PAGE_BLEED <= geometry.bar.top, "the bleed stays off the bar");
        assert_eq!(geometry.body.bottom, 104.0 + 48.0 * 7.0 - 8.0);
    }
}
