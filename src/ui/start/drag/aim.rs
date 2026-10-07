//! Where a lifted tile is aimed. Over a tile only its left and right quarters
//! insert; its middle half is the merge zone, so a tile never slides out from
//! under a pointer aiming at its centre. An insertion reflows only after
//! 150 ms of stillness in its zone, and for 400 ms after a reflow targets are
//! hit against the places the eye was still following. A merge dwell measures
//! stillness: it starts again whenever the pointer moves more than 4 DIP. The
//! page-flip zones sit in Start's side margins and up to 24 DIP beyond its
//! edge, at grid height, never over a tile. Off the grid the ghost hides and a
//! release cancels.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::{
    AIM_MEMORY, AimSlot, DOT_DWELL, DragFrame, DragSession, DragSource, DragTarget, Dwell,
    DwellZone, EDGE_DWELL, EDGE_ZONE, FOLDER_DWELL, Pending, STILL_DISTANCE,
};
use crate::config::{GRID_ROWS, StartItem};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::start::flow::{PITCH, flow, footprints};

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
        let lifted_here = self.source == DragSource::Page && self.item.page == frame.page;
        (0..frame.items.len())
            .filter(|index| !(lifted_here && *index == self.item.index))
            .collect()
    }

    /// The page's slots with the ghost at the insertion, relative to the grid.
    pub(super) fn slots(&self, frame: &DragFrame<'_>) -> Vec<AimSlot> {
        let mut order: Vec<Option<usize>> = self.others(frame).into_iter().map(Some).collect();
        let at = self.insert_index.min(order.len());
        order.insert(at, None);
        let sizes = order.iter().map(|slot| match slot {
            Some(index) => frame.items[*index].size(),
            None => self.size,
        });
        let placed = flow(&footprints(sizes), crate::config::GRID_COLUMNS);
        order
            .into_iter()
            .zip(placed)
            .map(|(item, placed)| AimSlot {
                item,
                rect: placed.bounds(0.0, 0.0),
                overflows: placed.row + placed.rows > GRID_ROWS,
            })
            .collect()
    }

    /// Aim over the page: the pointer is inside Start, or beside it.
    pub(super) fn aim_page(&mut self, frame: &DragFrame<'_>, point: LogicalPoint, now: Instant) {
        self.over_tile = None;
        self.target = DragTarget::Page;
        let dot = frame
            .dots
            .iter()
            .find(|(bounds, _)| bounds.contains(point))
            .map(|(_, page)| *page);
        if let Some(dot) = dot {
            self.target = DragTarget::OffGrid;
            self.pending = None;
            if dot != frame.page {
                self.set_dwell(DwellZone::Dot(dot), DOT_DWELL, None, now);
            }
            return;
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
            self.pending = None;
            if frame.page > 0 {
                self.set_dwell(DwellZone::LeftEdge, EDGE_DWELL, None, now);
            } else {
                self.clear_dwell(false);
            }
            return;
        }
        if in_body && grid.x >= width && grid.x < width + outer {
            self.pending = None;
            if !last || !self.others(frame).is_empty() {
                let zone = DwellZone::RightEdge { new_page: last };
                self.set_dwell(zone, EDGE_DWELL, None, now);
            } else {
                self.clear_dwell(false);
            }
            return;
        }
        if !in_body || grid.x < 0.0 || grid.x >= width {
            self.target = DragTarget::OffGrid;
            self.clear_dwell(false);
            self.pending = None;
            return;
        }
        let current = self.slots(frame);
        let remembered = self
            .aim
            .as_ref()
            .filter(|(_, until)| now < *until)
            .map(|(slots, _)| slots.as_slice());
        let find = |slots: &[AimSlot]| {
            slots
                .iter()
                .copied()
                .find(|slot| !slot.overflows && slot.rect.contains(grid))
        };
        let mut over = remembered.and_then(find);
        if over.is_none_or(|slot| slot.item.is_none()) {
            over = find(&current);
        }
        let Some(over) = over else {
            self.clear_dwell(false);
            let row = (grid.y / PITCH).floor();
            let column = (grid.x / PITCH).floor();
            let before = current
                .iter()
                .filter(|slot| slot.item.is_some())
                .filter(|slot| {
                    let slot_row = (slot.rect.top / PITCH).round();
                    let slot_column = (slot.rect.left / PITCH).round();
                    slot_row < row || (slot_row == row && slot_column < column)
                })
                .count();
            self.settle(before, point, now);
            return;
        };
        let Some(tile) = over.item else {
            // Over the ghost: nothing changes, and only a merge dwell lingers.
            self.pending = None;
            if self
                .dwell
                .is_some_and(|dwell| !matches!(dwell.zone, DwellZone::Merge(_)))
            {
                self.clear_dwell(true);
            }
            return;
        };
        self.over_tile = Some(tile);
        let fraction = (grid.x - over.rect.left) / over.rect.width();
        if (0.25..=0.75).contains(&fraction) {
            self.pending = None;
            let mergeable = frame.edit && !self.is_folder;
            if mergeable {
                self.merge_dwell(tile, point, now);
            } else {
                self.clear_dwell(false);
            }
            return;
        }
        self.clear_dwell(false);
        let rest = self.others(frame);
        let index = rest
            .iter()
            .position(|item| *item == tile)
            .unwrap_or(rest.len());
        let candidate = if fraction < 0.25 { index } else { index + 1 };
        self.settle(candidate, point, now)
    }

    /// Aim inside the open folder, or report that the pointer left its panel.
    pub(super) fn aim_folder(&mut self, frame: &DragFrame<'_>, point: LogicalPoint) -> Option<()> {
        let folder = frame.folder?;
        if !folder.panel.contains(point) {
            return None;
        }
        self.clear_dwell(false);
        self.pending = None;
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

    /// Ask for the insertion at `candidate` once the pointer rests in its zone.
    fn settle(&mut self, candidate: usize, point: LogicalPoint, now: Instant) {
        if candidate == self.insert_index {
            self.pending = None;
            return;
        }
        if let Some(pending) = self.pending {
            if pending.index == candidate && distance(point, pending.point) <= STILL_DISTANCE {
                return;
            }
        }
        self.pending = Some(Pending {
            index: candidate,
            point,
            since: now,
        });
    }

    /// Apply a settled insertion, remembering the slots the eye followed.
    pub(super) fn apply_insertion(&mut self, frame: &DragFrame<'_>, index: usize, now: Instant) {
        self.aim = Some((self.slots(frame), now + AIM_MEMORY));
        self.insert_index = index;
        self.pending = None;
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

/// A rectangle relative to the grid, moved into Start's DIPs.
pub(in crate::ui::start) fn on_grid(rect: LogicalRect, body: LogicalRect) -> LogicalRect {
    LogicalRect {
        left: rect.left + body.left,
        top: rect.top + body.top,
        right: rect.right + body.left,
        bottom: rect.bottom + body.top,
    }
}
