//! Where a lifted tile is aimed. Over the grid it snaps to the cell nearest
//! its top-left, keeping the pointer where it holds the tile, and the drop is
//! planned there at once: the tiles it covers go to their nearest free cells,
//! or the drop is refused when one has nowhere to go. The plan is made from
//! where the tiles sit, never from where it shows them, so it holds still
//! under a still pointer. In edit mode a tile's middle half is the merge zone
//! instead, so a tile never slides away from a pointer aiming at its centre;
//! a merge dwell measures stillness: it starts again whenever the pointer
//! moves more than 4 DIP. The page-flip zones sit in Start's side margins and
//! up to 24 DIP beyond its edge, at grid height, never over a tile. Off the
//! grid the ghost hides and a release cancels.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::{
    DOT_DWELL, DragFrame, DragSession, DragSource, DragTarget, DropPlan, Dwell, DwellZone,
    EDGE_DWELL, EDGE_ZONE, FOLDER_DWELL, STILL_DISTANCE,
};
use crate::config::{
    Anchor, CellPlacement, GRID_COLUMNS, GRID_ROWS, StartItem, TileSize, cell_at, make_room,
    on_grid as inside,
};
use crate::render::LogicalPoint;
use crate::ui::start::flow::{PITCH, Placed};

/// A folder's tiles sit on a pitch of 96 DIP, four across, each 88 wide.
const FOLDER_PITCH: f32 = 96.0;
const FOLDER_TILE: f32 = 88.0;
const FOLDER_COLUMNS: f32 = 4.0;
/// A folder's first column, from the panel's left.
const FOLDER_LEFT: f32 = 16.0;

pub(super) fn distance(first: LogicalPoint, second: LogicalPoint) -> f32 {
    (first.x - second.x).hypot(first.y - second.y)
}

impl DragSession {
    /// The page indices of the current page's items other than the lifted one.
    pub(in crate::ui::start) fn others(&self, frame: &DragFrame<'_>) -> Vec<usize> {
        let lifted_here = matches!(self.source, DragSource::Page | DragSource::Resize)
            && self.item.page == frame.page;
        (0..frame.items.len())
            .filter(|index| !(lifted_here && *index == self.item.index))
            .collect()
    }

    /// The cells of the other items on the grid, by page index, as the drop
    /// leaves them, counting a folder's hidden tiles as the edit does: a
    /// folder the lifted tile leaves holding one shown tile alone becomes
    /// that tile, medium, at the folder's place, and one it leaves empty goes.
    fn other_cells(&self, frame: &DragFrame<'_>) -> Vec<(usize, CellPlacement)> {
        let left_behind = match frame.items.get(self.item.index) {
            Some(StartItem::Folder { tiles, hidden, .. })
                if self.source == DragSource::Folder && self.item.page == frame.page =>
            {
                Some((tiles.len().saturating_sub(1), *hidden))
            }
            _ => None,
        };
        self.others(frame)
            .into_iter()
            .filter_map(|index| {
                let mut cell = *frame.cells.get(index)?;
                if index == self.item.index {
                    match left_behind {
                        Some((0, 0)) => return None,
                        Some((1, 0)) => (cell.columns, cell.rows) = TileSize::Medium.cells(),
                        _ => {}
                    }
                }
                Some((index, cell))
            })
            .filter(|(_, cell)| inside(*cell))
            .collect()
    }

    /// The drop of the lifted tile at `anchor`: where every other item goes,
    /// pushed aside or swapped into the place the tile left on this page.
    pub(super) fn plan_at(&self, frame: &DragFrame<'_>, anchor: Anchor) -> DropPlan {
        let others = self.other_cells(frame);
        let cells: Vec<CellPlacement> = others.iter().map(|(_, cell)| *cell).collect();
        let dropped = cell_at(anchor, self.size.cells());
        let lifted_here = matches!(self.source, DragSource::Page | DragSource::Resize)
            && self.item.page == frame.page;
        let vacated = frame
            .cells
            .get(self.item.index)
            .copied()
            .filter(|_| lifted_here);
        DropPlan {
            anchor,
            cells: make_room(&cells, dropped, vacated)
                .map(|pushed| others.iter().map(|(index, _)| *index).zip(pushed).collect()),
        }
    }

    /// Plan the drop at `anchor`; whether the plan changed.
    pub(super) fn replan(&mut self, frame: &DragFrame<'_>, anchor: Option<Anchor>) -> bool {
        let plan = anchor.map(|anchor| self.plan_at(frame, anchor));
        let changed = plan != self.plan;
        self.plan = plan;
        changed
    }

    /// The cell nearest the lifted tile's top-left, kept on the grid.
    fn anchor_under(&self, frame: &DragFrame<'_>) -> Anchor {
        let (columns, rows) = self.size.cells();
        let cell = |offset: f32, last: u32| (offset / PITCH).round().clamp(0.0, last as f32) as u32;
        let left = self.pointer.x - self.grab.x - frame.body.left;
        let top = self.pointer.y - self.grab.y - frame.body.top;
        (
            cell(left, GRID_COLUMNS.saturating_sub(columns)),
            cell(top, GRID_ROWS.saturating_sub(rows)),
        )
    }

    /// Aim over the page: the pointer is inside Start, or beside it. Returns
    /// whether the drop's plan changed.
    pub(super) fn aim_page(&mut self, frame: &DragFrame<'_>, point: LogicalPoint, now: Instant) -> bool {
        self.over_tile = None;
        self.target = DragTarget::Page;
        let dot = frame
            .dots
            .iter()
            .find(|(bounds, _)| bounds.contains(point))
            .map(|(_, page)| *page);
        if let Some(dot) = dot {
            self.target = DragTarget::OffGrid;
            if dot != frame.page {
                self.set_dwell(DwellZone::Dot(dot), DOT_DWELL, None, now);
            }
            return self.replan(frame, None);
        }
        let body = frame.body;
        let grid = LogicalPoint {
            x: point.x - body.left,
            y: point.y - body.top,
        };
        let width = body.width();
        let height = GRID_ROWS as f32 * PITCH - (PITCH - crate::ui::start::flow::CELL);
        let in_body = grid.y >= 0.0 && grid.y < height;
        let outer = body.left + EDGE_ZONE;
        let last = frame.page + 1 >= frame.page_count;
        if in_body && grid.x < 0.0 && grid.x >= -outer {
            if frame.page > 0 {
                self.set_dwell(DwellZone::LeftEdge, EDGE_DWELL, None, now);
            } else {
                self.clear_dwell(false);
            }
            return self.replan(frame, None);
        }
        if in_body && grid.x >= width && grid.x < width + outer {
            if !last || !self.others(frame).is_empty() {
                let zone = DwellZone::RightEdge { new_page: last };
                self.set_dwell(zone, EDGE_DWELL, None, now);
            } else {
                self.clear_dwell(false);
            }
            return self.replan(frame, None);
        }
        if !in_body || grid.x < 0.0 || grid.x >= width {
            self.target = DragTarget::OffGrid;
            self.clear_dwell(false);
            return self.replan(frame, None);
        }
        let over = self
            .other_cells(frame)
            .into_iter()
            .find(|(_, cell)| Placed::from(*cell).bounds(0.0, 0.0).contains(grid));
        if let Some((tile, cell)) = over {
            self.over_tile = Some(tile);
            let rect = Placed::from(cell).bounds(0.0, 0.0);
            let fraction = (grid.x - rect.left) / rect.width();
            let mergeable = frame.edit && !self.is_folder;
            if mergeable && (0.25..=0.75).contains(&fraction) {
                self.merge_dwell(tile, point, now);
                return self.replan(frame, None);
            }
        }
        self.clear_dwell(false);
        let anchor = self.anchor_under(frame);
        if self.plan.as_ref().is_some_and(|plan| plan.anchor == anchor) {
            return false;
        }
        self.replan(frame, Some(anchor))
    }

    /// Aim inside the open folder, or report that the pointer left its panel.
    pub(super) fn aim_folder(&mut self, frame: &DragFrame<'_>, point: LogicalPoint) -> Option<()> {
        let folder = frame.folder?;
        if !folder.panel.contains(point) {
            return None;
        }
        self.clear_dwell(false);
        self.plan = None;
        self.target = DragTarget::Folder;
        let own = self.source == DragSource::Folder
            && self.item.page == frame.page
            && self.item.index == folder.index;
        let rest = folder.count - usize::from(own);
        let x = point.x - folder.panel.left - FOLDER_LEFT;
        let y = point.y - folder.panel.top - folder.body_top + folder.scroll;
        let column = (x / FOLDER_PITCH).floor().clamp(0.0, FOLDER_COLUMNS - 1.0);
        let row = (y / FOLDER_PITCH).floor().max(0.0);
        let half = ((x - column * FOLDER_PITCH) / FOLDER_TILE >= 0.5) as usize;
        let insert = (row * FOLDER_COLUMNS + column) as usize + half;
        self.folder_insert = insert.min(rest);
        Some(())
    }

    /// Start a dwell for `zone`. With `anchor` it measures stillness: the
    /// same zone after more than 4 DIP of movement starts it again, unless the
    /// merge already fired.
    fn set_dwell(
        &mut self,
        zone: DwellZone,
        length: Duration,
        anchor: Option<LogicalPoint>,
        now: Instant,
    ) {
        if let Some(dwell) = self.dwell {
            if dwell.zone == zone {
                let still = match (anchor, dwell.anchor) {
                    (Some(point), Some(from)) => distance(point, from) <= STILL_DISTANCE,
                    _ => true,
                };
                if still || self.merge.is_some() {
                    return;
                }
            }
        }
        self.spring_at = None;
        self.dwell = Some(Dwell {
            zone,
            started: now,
            length,
            anchor,
        });
    }

    /// End any dwell and spring; the merge goes too unless `keep_merge`.
    pub(super) fn clear_dwell(&mut self, keep_merge: bool) {
        self.dwell = None;
        self.spring_at = None;
        if !keep_merge {
            self.merge = None;
        }
    }

    fn merge_dwell(&mut self, tile: usize, point: LogicalPoint, now: Instant) {
        if self.merge.is_some_and(|merged| merged != tile) {
            self.merge = None;
        }
        self.set_dwell(DwellZone::Merge(tile), FOLDER_DWELL, Some(point), now);
    }

    /// Whether the pointer is beside Start: within 24 DIP of its left or right
    /// edge, at grid height.
    pub(super) fn is_beside(frame: &DragFrame<'_>, point: LogicalPoint) -> bool {
        let top = frame.body.top;
        let height = GRID_ROWS as f32 * PITCH - (PITCH - crate::ui::start::flow::CELL);
        let at_grid_height = point.y >= top && point.y < top + height;
        let left = point.x < 0.0 && point.x >= -EDGE_ZONE;
        let right = point.x >= frame.size.width && point.x < frame.size.width + EDGE_ZONE;
        at_grid_height && (left || right)
    }
}

/// Whether the item at `index` is a folder.
pub(super) fn is_folder(items: &[StartItem], index: usize) -> bool {
    matches!(items.get(index), Some(StartItem::Folder { .. }))
}
