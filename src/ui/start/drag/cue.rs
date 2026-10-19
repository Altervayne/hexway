//! What a drag shows of itself beyond its place: the merge it aims at (still
//! holding, or ready once the hold is done), whether the pointer has settled
//! over it so the lifted tile may shrink, and what a size handle asks for: a
//! tile's nearest size, or a group's or a label's footprint a cell at a time.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{DragSession, DragTarget, DwellZone, SETTLE};
use crate::config::{FootprintBounds, GRID_COLUMNS, GRID_ROWS, TileSize};
use crate::render::LogicalPoint;
use crate::ui::start::flow::PITCH;

/// A merge the drag aims at: the item at a page index, and whether the hold
/// is done so a release merges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::start) struct MergeCue {
    pub(in crate::ui::start) index: usize,
    pub(in crate::ui::start) ready: bool,
}

impl DragSession {
    /// The merge under the pointer: holding from the first moment over a
    /// tile's middle, ready once the hold is done.
    pub(in crate::ui::start) fn merge_cue(&self) -> Option<MergeCue> {
        if self.target != DragTarget::Page {
            return None;
        }
        if let Some(index) = self.merge {
            return Some(MergeCue { index, ready: true });
        }
        match self.dwell.map(|dwell| dwell.zone) {
            Some(DwellZone::Merge(index)) => Some(MergeCue { index, ready: false }),
            _ => None,
        }
    }

    /// When the hold under way began, to restart its trace with it.
    pub(in crate::ui::start) fn hold_began(&self) -> Option<Instant> {
        self.dwell
            .filter(|dwell| matches!(dwell.zone, DwellZone::Merge(_)))
            .map(|dwell| dwell.started)
    }

    /// Note the pointer settled once it has rested within 4 DIP long enough
    /// by `now`.
    pub(super) fn settle_by(&mut self, now: Instant) {
        self.settled |= now >= self.settle.1 + SETTLE;
    }

    /// Arm a merge whose hold is done by `now`, though its deadline has not
    /// fired yet: a release right after the hold still merges.
    pub(super) fn merge_due_by(&mut self, now: Instant) {
        if let Some(dwell) = self.dwell {
            if let DwellZone::Merge(tile) = dwell.zone {
                if now >= dwell.started + dwell.length {
                    self.dwell = None;
                    self.merge = Some(tile);
                }
            }
        }
    }

    /// When the pointer, resting over a merge target, settles.
    pub(super) fn settle_deadline(&self) -> Option<Instant> {
        (self.merge_cue().is_some() && !self.settled).then_some(self.settle.1 + SETTLE)
    }

    /// The size a tile's size handle asks for at `point`: the cells under it,
    /// rounded, read as the nearest size.
    pub(super) fn resized(&self, point: LogicalPoint) -> TileSize {
        let cells = |offset: f32| ((offset + 4.0) / PITCH).round().clamp(1.0, 4.0);
        let columns = cells(point.x - self.origin.left);
        let rows = cells(point.y - self.origin.top);
        if rows >= 3.0 {
            TileSize::Large
        } else if columns >= 3.0 {
            TileSize::Wide
        } else if columns >= 2.0 || rows >= 2.0 {
            TileSize::Medium
        } else {
            TileSize::Small
        }
    }

    /// The footprint a group's or a label's size handle asks for at `point`:
    /// whole cells from the item's anchor `cell`, kept inside `bounds` and on
    /// the grid. The pointer keeps the place on the handle it pressed.
    pub(super) fn resized_cells(&self, point: LogicalPoint, bounds: FootprintBounds, cell: (u32, u32)) -> (u32, u32) {
        let held_x = self.grab.x - self.origin.width();
        let held_y = self.grab.y - self.origin.height();
        let cells = |offset: f32| ((offset + PITCH - crate::ui::start::flow::CELL) / PITCH).round().max(1.0) as u32;
        let columns = cells(point.x - self.origin.left - held_x);
        let rows = cells(point.y - self.origin.top - held_y);
        let held = bounds.clamp(crate::config::Footprint::new(columns, rows));
        let columns = held.columns.min(GRID_COLUMNS.saturating_sub(cell.0)).max(bounds.minimum.columns);
        let rows = held.rows.min(GRID_ROWS.saturating_sub(cell.1)).max(bounds.minimum.rows);
        (columns, rows)
    }
}
