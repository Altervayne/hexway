//! What a drag aims over, as it is on screen now, in Start's DIPs: the
//! current page's items and their cells, the page dots, the open folder's
//! panel, and each tab panel's strip and well with the tab it shows. The
//! frame is taken again at every move, so a drag always aims at what is
//! there, never at what was there when it lifted.

// -- Crate Imports --
use super::EDGE_ZONE;
use crate::config::{CellPlacement, GridBounds, StartItem};
use crate::render::{LogicalRect, LogicalSize};
use crate::ui::start::flow::{CELL, PITCH};

/// An item a drag aims at: one on the page by its index, or one in the tab
/// a panel shows, by the panel's index and the item's place in the tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::start) struct Spot {
    pub(in crate::ui::start) index: usize,
    pub(in crate::ui::start) inner: Option<usize>,
}

impl Spot {
    pub(in crate::ui::start) fn page(index: usize) -> Spot {
        Spot { index, inner: None }
    }
}

/// The open folder's panel, as a drag aims into it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui::start) struct FolderFrame {
    /// The folder, on the page or in a tab.
    pub(in crate::ui::start) spot: Spot,
    pub(in crate::ui::start) panel: LogicalRect,
    /// Where the panel's first row of tiles starts, below its top.
    pub(in crate::ui::start) body_top: f32,
    pub(in crate::ui::start) scroll: f32,
    /// How many tiles the folder shows.
    pub(in crate::ui::start) count: usize,
    /// The folder's tile and the way between it and the panel: the pointer
    /// crosses it right after the folder springs open, and the panel stays.
    pub(in crate::ui::start) approach: LogicalRect,
}

/// A tab panel on the page, as a drag aims into it.
#[derive(Clone, Debug)]
pub(in crate::ui::start) struct PanelFrame<'a> {
    /// The panel's index on the page.
    pub(in crate::ui::start) index: usize,
    /// The tab it shows, and that tab's items and their cells.
    pub(in crate::ui::start) shown: usize,
    pub(in crate::ui::start) items: &'a [StartItem],
    pub(in crate::ui::start) cells: &'a [CellPlacement],
    /// The tab's grid, and where its first cell starts.
    pub(in crate::ui::start) grid: GridBounds,
    pub(in crate::ui::start) origin: (f32, f32),
    pub(in crate::ui::start) band: LogicalRect,
    pub(in crate::ui::start) well: LogicalRect,
    /// Each pill shown, by its tab.
    pub(in crate::ui::start) pills: Vec<(usize, LogicalRect)>,
}

/// What the page a drag aims over looks like now, in Start's DIPs.
#[derive(Clone, Debug)]
pub(in crate::ui::start) struct DragFrame<'a> {
    pub(in crate::ui::start) size: LogicalSize,
    /// The grid column, and the grid's area in it: its cells start at its
    /// top-left.
    pub(in crate::ui::start) column: LogicalRect,
    pub(in crate::ui::start) body: LogicalRect,
    /// The page's grid as this screen shows it: what a drop places within.
    pub(in crate::ui::start) grid: GridBounds,
    /// The current page's items, and the cell each sits at.
    pub(in crate::ui::start) items: &'a [StartItem],
    pub(in crate::ui::start) cells: &'a [CellPlacement],
    pub(in crate::ui::start) page: usize,
    pub(in crate::ui::start) page_count: usize,
    pub(in crate::ui::start) edit: bool,
    /// The page dots as last drawn.
    pub(in crate::ui::start) dots: Vec<(LogicalRect, usize)>,
    pub(in crate::ui::start) folder: Option<FolderFrame>,
    /// The tab panels as last drawn.
    pub(in crate::ui::start) panels: Vec<PanelFrame<'a>>,
    /// The cells the page keeps for its items a screen of fewer rows shows
    /// away from it, each by the page and the place it shows on: no drop
    /// takes them.
    pub(in crate::ui::start) reserved: Vec<((usize, usize), CellPlacement)>,
}

impl DragFrame<'_> {
    /// The item `spot` names.
    pub(in crate::ui::start) fn item(&self, spot: Spot) -> Option<&StartItem> {
        match spot.inner {
            None => self.items.get(spot.index),
            Some(inner) => self.panel(spot.index)?.items.get(inner),
        }
    }

    /// The panel at page index `index`, as last drawn.
    pub(in crate::ui::start) fn panel(&self, index: usize) -> Option<&PanelFrame<'_>> {
        self.panels.iter().find(|panel| panel.index == index)
    }

    /// The height of the grid's rows the screen shows.
    pub(in crate::ui::start) fn grid_height(&self) -> f32 {
        self.grid.rows as f32 * PITCH - (PITCH - CELL)
    }

    /// The page-flip zones left and right of the grid, at the height of the
    /// rows shown: the grid column's gutters, and 24 DIP past Start's edge on
    /// a side the column reaches; never over the side panel.
    pub(in crate::ui::start) fn edge_zones(&self) -> (LogicalRect, LogicalRect) {
        let beyond = |touches: bool| if touches { EDGE_ZONE } else { 0.0 };
        let (top, bottom) = (self.body.top, self.body.top + self.grid_height());
        let left = LogicalRect {
            left: self.column.left - beyond(self.column.left <= 0.0),
            top,
            right: self.body.left,
            bottom,
        };
        let right = LogicalRect {
            left: self.body.right,
            top,
            right: self.column.right + beyond(self.column.right >= self.size.width),
            bottom,
        };
        (left, right)
    }
}
