//! Where a lifted tile is aimed. Over the grid it snaps to the cell nearest
//! its top-left, keeping the pointer where it holds the tile, and the drop is
//! planned there at once: the tiles it covers go to their nearest free cells,
//! or the drop is refused when one has nowhere to go. The plan is made from
//! where the tiles sit, never from where it shows them, so it holds still
//! under a still pointer. A tile's middle half is the merge zone instead, in
//! and out of edit mode, so a tile never slides away from a pointer aiming at
//! its centre; a merge dwell measures stillness: it starts again whenever the
//! pointer moves more than 4 DIP, and a merge belongs to the page it was
//! aimed on: a page flip or a dwell toward one ends it. The page-flip zones
//! sit in the grid column's margins and up to 24 DIP beyond Start's edge on
//! the column's side, at the height of the rows shown, never over a tile or
//! the side panel. Over a tab panel the strip and the well take the aim
//! (`aim_tabs`); outside it, the drop is kept clear of the panel, so one on
//! its way in never pushes it away, and refused where it has no room clear
//! of it: only a lifted panel moves a panel. Off the grid the ghost hides and
//! a release cancels.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::{
    DOT_DWELL, DragFrame, DragSession, DragSource, DragTarget, DropPlan, Dwell, DwellZone,
    EDGE_DWELL, EDGE_ZONE, FOLDER_DWELL, STILL_DISTANCE, Spot,
};
use crate::config::{Anchor, CellPlacement, StartItem, cell_at, cut_to_rows, make_room};
use crate::render::LogicalPoint;
use crate::ui::start::flow::{PITCH, Placed};

pub(super) fn distance(first: LogicalPoint, second: LogicalPoint) -> f32 {
    (first.x - second.x).hypot(first.y - second.y)
}

impl DragSession {
    /// Whether the lifted item sits on the page shown, not in a tab or a
    /// group there.
    pub(super) fn lifted_on_page(&self, frame: &DragFrame<'_>) -> bool {
        matches!(self.source, DragSource::Page | DragSource::Resize)
            && self.item.page == frame.page
            && self.item.tab.is_none()
            && self.item.folder_index.is_none()
    }

    /// The page indices of the current page's items other than the lifted one.
    pub(in crate::ui::start) fn others(&self, frame: &DragFrame<'_>) -> Vec<usize> {
        let lifted_here = self.lifted_on_page(frame);
        (0..frame.items.len())
            .filter(|index| !(lifted_here && *index == self.item.index))
            .collect()
    }

    /// The cells of the other items on the grid, by page index, as the drop
    /// leaves them: a folder the lifted tile leaves keeps its place and size,
    /// as the edit keeps it.
    pub(super) fn other_cells(&self, frame: &DragFrame<'_>) -> Vec<(usize, CellPlacement)> {
        self.others(frame)
            .into_iter()
            .filter_map(|index| Some((index, cut_to_rows(*frame.cells.get(index)?, frame.grid.rows))))
            .filter(|(_, cell)| frame.grid.holds(*cell))
            .collect()
    }

    /// The drop of the lifted tile at `anchor`: where every other item goes,
    /// pushed aside or swapped into the place the tile left on this page.
    /// Only a lifted tab panel moves a tab panel, and the cells the page
    /// keeps for its items shown away from it never move: a drop that would
    /// move either has no room.
    pub(super) fn plan_at(&self, frame: &DragFrame<'_>, anchor: Anchor) -> DropPlan {
        let others = self.other_cells(frame);
        let lifted = (self.item.page, self.item.index);
        let reserved: Vec<CellPlacement> =
            frame.reserved.iter().filter(|(shown, _)| *shown != lifted).map(|(_, cell)| *cell).collect();
        let cells: Vec<CellPlacement> = others.iter().map(|(_, cell)| *cell).chain(reserved.iter().copied()).collect();
        let dropped = cell_at(anchor, self.footprint);
        let vacated = frame
            .cells
            .get(self.item.index)
            .copied()
            .filter(|_| self.lifted_on_page(frame));
        let moves_kept = |pushed: &[CellPlacement]| {
            let (pushed, kept) = pushed.split_at(others.len());
            let moves_panel = others.iter().zip(pushed).any(|((index, cell), moved)| {
                cell != moved && matches!(frame.items.get(*index), Some(StartItem::Panel(_)))
            });
            kept != reserved.as_slice() || (moves_panel && !self.panel)
        };
        DropPlan {
            anchor,
            cells: make_room(frame.grid, &cells, dropped, vacated)
                .filter(|pushed| !moves_kept(pushed))
                .map(|pushed| others.iter().map(|(index, _)| *index).zip(pushed).collect()),
            tab: None,
        }
    }

    /// Plan the drop at `anchor`; whether the plan changed.
    pub(super) fn replan(&mut self, frame: &DragFrame<'_>, anchor: Option<Anchor>) -> bool {
        let plan = anchor.map(|anchor| self.plan_at(frame, anchor));
        self.set_plan(plan)
    }

    /// Take `plan`; whether it changed.
    pub(super) fn set_plan(&mut self, plan: Option<DropPlan>) -> bool {
        let changed = plan != self.plan;
        self.plan = plan;
        changed
    }

    /// The cell nearest the lifted tile's top-left, kept on the grid.
    fn anchor_under(&self, frame: &DragFrame<'_>) -> Anchor {
        let (columns, rows) = self.footprint;
        let cell = |offset: f32, last: u32| (offset / PITCH).round().clamp(0.0, last as f32) as u32;
        let left = self.pointer.x - self.grab.x - frame.body.left;
        let top = self.pointer.y - self.grab.y - frame.body.top;
        (
            cell(left, frame.grid.columns.saturating_sub(columns)),
            cell(top, frame.grid.rows.saturating_sub(rows)),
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
                self.merge = None;
                self.set_dwell(DwellZone::Dot(dot), DOT_DWELL, None, now);
            }
            return self.replan(frame, None);
        }
        if let Some(changed) = self.aim_panels(frame, point, now) {
            return changed;
        }
        let body = frame.body;
        let grid = LogicalPoint {
            x: point.x - body.left,
            y: point.y - body.top,
        };
        let width = body.width();
        let in_body = grid.y >= 0.0 && grid.y < frame.grid_height();
        let (left_zone, right_zone) = frame.edge_zones();
        let last = frame.page + 1 >= frame.page_count;
        if left_zone.contains(point) {
            if frame.page > 0 {
                self.merge = None;
                self.set_dwell(DwellZone::LeftEdge, EDGE_DWELL, None, now);
            } else {
                self.clear_dwell(false);
            }
            return self.replan(frame, None);
        }
        if right_zone.contains(point) {
            if !last || !self.others(frame).is_empty() {
                let zone = DwellZone::RightEdge { new_page: last };
                self.merge = None;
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
            let spot = Spot::page(tile);
            self.over_tile = Some(spot);
            let rect = Placed::from(cell).bounds(0.0, 0.0);
            if self.aims_to_merge(frame, spot, (grid.x - rect.left) / rect.width()) {
                self.merge_dwell(frame.page, spot, point, now);
                return self.replan(frame, None);
            }
        }
        self.clear_dwell(false);
        let under = self.anchor_under(frame);
        let Some(anchor) = self.clear_of_panels(frame, under, grid) else {
            // No room clear of the tab panels: the drop is refused where it
            // aims, said on release, and never pushes a panel.
            let refused = DropPlan {
                anchor: under,
                cells: None,
                tab: None,
            };
            return self.set_plan(Some(refused));
        };
        let same = self.plan.as_ref().is_some_and(|plan| plan.anchor == anchor && plan.tab.is_none());
        if same {
            return false;
        }
        self.replan(frame, Some(anchor))
    }

    /// Whether a release over `spot` at `fraction` of its width would merge:
    /// its middle half, for a tile onto a tile or a group, in and out of edit
    /// mode alike; the hold is what keeps a drag from grouping by accident.
    pub(super) fn aims_to_merge(&self, frame: &DragFrame<'_>, spot: Spot, fraction: f32) -> bool {
        // A label or a panel is pushed like any item, but never merges.
        let onto_merges = matches!(frame.item(spot), Some(StartItem::Tile(_) | StartItem::Folder { .. }));
        !self.never_merges && onto_merges && (0.25..=0.75).contains(&fraction)
    }

    /// Whether the lifted item comes from `spot` on the page shown: it, or a
    /// tile of the group there.
    pub(super) fn from(&self, frame: &DragFrame<'_>, spot: Spot) -> bool {
        self.item.page == frame.page
            && self.item.index == spot.index
            && self.item.tab.map(|place| place.index) == spot.inner
    }

    /// Start a dwell for `zone`. With `anchor` it measures stillness: the
    /// same zone after more than 4 DIP of movement starts it again, unless the
    /// merge already fired.
    pub(super) fn set_dwell(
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

    /// Hold over `tile` on `page`. A merge or a hold aimed on another page
    /// ends: the item at the same place there is another target.
    pub(super) fn merge_dwell(&mut self, page: usize, tile: Spot, point: LogicalPoint, now: Instant) {
        if self.merge_page != page {
            self.clear_dwell(false);
            self.merge_page = page;
        }
        if self.merge.is_some_and(|merged| merged != tile) {
            self.merge = None;
        }
        self.set_dwell(DwellZone::Merge(tile), FOLDER_DWELL, Some(point), now);
    }

    /// Whether the pointer is beside Start, on the grid column's side: within
    /// 24 DIP of its edge there, at grid height.
    pub(super) fn is_beside(frame: &DragFrame<'_>, point: LogicalPoint) -> bool {
        let top = frame.body.top;
        let at_grid_height = point.y >= top && point.y < top + frame.grid_height();
        let left = frame.column.left <= 0.0 && point.x < 0.0 && point.x >= -EDGE_ZONE;
        let width = frame.size.width;
        let right = frame.column.right >= width && point.x >= width && point.x < width + EDGE_ZONE;
        at_grid_height && (left || right)
    }
}

/// Whether the item at `spot` is a folder.
pub(super) fn is_folder(frame: &DragFrame<'_>, spot: Spot) -> bool {
    matches!(frame.item(spot), Some(StartItem::Folder { .. }))
}
