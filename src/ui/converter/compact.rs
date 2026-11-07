//! What the window sizes by its height. A window shorter than its full 400
//! DIPs, down to 360, has the rail's search box 28 DIPs tall instead of 32, its
//! rows 24 instead of 28 and its group headers 20 instead of 24, so the list
//! shows more of itself. The page keeps its places, the key hints follow the
//! window's foot and the picker's sheet takes the height that is left. The
//! search box's width follows the rail's column.

// -- Crate Imports --
use super::page::FULL_HEIGHT;
use crate::render::LogicalRect;

/// The rail's sizes at one window height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Metrics {
    /// The search box, at the column's top under the title bar.
    pub(super) search: LogicalRect,
    /// Where the list starts under it.
    pub(super) list_top: f32,
    /// The height of a kind's row, of a group's header, and the gap above a
    /// header that has a line above it.
    pub(super) row: f32,
    pub(super) header: f32,
    pub(super) header_gap: f32,
}

const FULL: Metrics = Metrics {
    search: LogicalRect { left: 8.0, top: 48.0, right: 144.0, bottom: 80.0 },
    list_top: 84.0,
    row: 28.0,
    header: 24.0,
    header_gap: 4.0,
};

const COMPACT: Metrics = Metrics {
    search: LogicalRect { left: 8.0, top: 44.0, right: 144.0, bottom: 72.0 },
    list_top: 74.0,
    row: 24.0,
    header: 20.0,
    header_gap: 2.0,
};

impl Metrics {
    /// The sizes in a window `height` tall.
    pub(super) fn of(height: f32) -> Metrics {
        if height < FULL_HEIGHT { COMPACT } else { FULL }
    }
}
