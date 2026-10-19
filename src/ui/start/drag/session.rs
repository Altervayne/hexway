//! A lifted tile from start to end: lifting it, routing each move (into the
//! open folder, onto the page or beside Start for a page flip, or outside),
//! firing the dwells as their deadlines pass, and the release. A release
//! outside Start or off the grid cancels and never unpins; a tile dropped back
//! on its own folder or its own cell changes nothing; a drop the page has no
//! room for is refused, and the tile flies home.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::aim::{distance, is_folder};
use super::{
    DragEffect, DragFrame, DragSession, DragSource, DragTarget, DwellZone, SPRING_OPEN, STILL_DISTANCE,
};
use crate::config::{Anchor, Footprint, ItemAddress, TileSize};
use crate::config::kept_inside;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::start::tiles::plate_size;

/// What a release does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::start) enum DragDrop {
    /// Dropped where it started.
    Nothing,
    /// Outside, off the grid, or back on its own folder: it flies home.
    Cancel,
    /// Where the page has no room for the tiles it would push aside: it flies
    /// home, and Start says why.
    Refused,
    /// To this cell of this page, the tiles it covers pushed aside.
    Place {
        page: usize,
        cell: Anchor,
    },
    /// Into the folder at this page index, at this index among its tiles.
    IntoFolder {
        folder: usize,
        index: Option<usize>,
    },
    /// Onto the middle of the tile at this page index.
    Merge(usize),
    Resize(Footprint),
}

impl DragSession {
    /// Lift `item`, whose box is `origin`, held at `point` at `now`.
    pub(in crate::ui::start) fn begin(
        source: DragSource,
        item: ItemAddress,
        never_merges: bool,
        size: TileSize,
        origin: LogicalRect,
        (point, now): (LogicalPoint, Instant),
    ) -> DragSession {
        DragSession {
            source,
            never_merges,
            freeform: None,
            settle: (point, now),
            settled: false,
            item,
            size,
            footprint: size.cells(),
            origin,
            grab: LogicalPoint {
                x: point.x - origin.left,
                y: point.y - origin.top,
            },
            pointer: point,
            plan: None,
            target: DragTarget::Page,
            dwell: None,
            merge: None,
            spring_at: None,
            folder_insert: 0,
            over_tile: None,
            added_page: false,
        }
    }

    /// The pointer moved to `point` at `now`.
    pub(in crate::ui::start) fn update(
        &mut self,
        frame: &DragFrame<'_>,
        point: LogicalPoint,
        now: Instant,
    ) -> Vec<DragEffect> {
        self.pointer = point;
        if distance(point, self.settle.0) > STILL_DISTANCE {
            self.settle = (point, now);
            self.settled = false;
        }
        self.settle_by(now);
        if self.source == DragSource::Resize {
            let cell = frame.cells.get(self.item.index).map(|cell| (cell.column, cell.row));
            match self.freeform {
                Some(bounds) => {
                    self.footprint = self.resized_cells(point, bounds, cell.unwrap_or((0, 0)));
                    self.size = plate_size(self.footprint, None);
                }
                None => {
                    self.size = self.resized(point);
                    self.footprint = self.size.cells();
                }
            }
            // Grown, it pushes from its own anchor, shifted inward at the edge.
            let anchor = frame.cells.get(self.item.index).map(|cell| {
                kept_inside((cell.column, cell.row), self.footprint)
            });
            return if self.replan(frame, anchor) {
                vec![DragEffect::Reflowed]
            } else {
                Vec::new()
            };
        }
        let mut effects = Vec::new();
        self.target = DragTarget::Page;
        let inside = point.x >= 0.0
            && point.y >= 0.0
            && point.x < frame.size.width
            && point.y < frame.size.height;
        if let Some(folder) = frame.folder.filter(|_| inside) {
            if self.aim_folder(frame, point).is_some() {
                return effects;
            }
            if folder.approach.contains(point) {
                self.target = DragTarget::OffGrid;
                self.clear_dwell(false);
                if self.replan(frame, None) {
                    effects.push(DragEffect::Reflowed);
                }
                return effects;
            }
            effects.push(DragEffect::CloseFolder);
        }
        if !inside && !DragSession::is_beside(frame, point) {
            self.target = DragTarget::Outside;
            self.over_tile = None;
            self.clear_dwell(false);
            if self.replan(frame, None) {
                effects.push(DragEffect::Reflowed);
            }
            return effects;
        }
        if self.aim_page(frame, point, now) {
            effects.push(DragEffect::Reflowed);
        }
        effects
    }

    /// Aim again where the pointer rests, after what is under it changed (a
    /// page flipped, a folder opened). The merge ring, the dwells and the
    /// drop's plan follow what is there now.
    pub(in crate::ui::start) fn aim_in_place(
        &mut self,
        frame: &DragFrame<'_>,
        now: Instant,
    ) -> Vec<DragEffect> {
        self.update(frame, self.pointer, now)
    }

    /// Fire whatever came due by `now`: a dwell, a folder springing open.
    pub(in crate::ui::start) fn advance(
        &mut self,
        frame: &DragFrame<'_>,
        now: Instant,
    ) -> Vec<DragEffect> {
        let mut effects = Vec::new();
        self.settle_by(now);
        if let Some(dwell) = self.dwell {
            if now >= dwell.started + dwell.length {
                self.dwell = None;
                match dwell.zone {
                    DwellZone::Dot(page) => {
                        effects.push(DragEffect::GoToPage(page))
                    }
                    DwellZone::LeftEdge if frame.page > 0 => {
                        effects.push(DragEffect::GoToPage(frame.page - 1))
                    }
                    DwellZone::LeftEdge => {}
                    DwellZone::RightEdge { new_page: true } => {
                        self.added_page = true;
                        effects.push(DragEffect::AddPage);
                    }
                    DwellZone::RightEdge { new_page: false } => {
                        effects.push(DragEffect::GoToPage(frame.page + 1))
                    }
                    DwellZone::Merge(tile) => {
                        self.merge = Some(tile);
                        let own = self.source == DragSource::Folder
                            && self.item.page == frame.page
                            && self.item.index == tile;
                        if is_folder(frame.items, tile) && !own {
                            self.spring_at = Some((dwell.started + SPRING_OPEN, tile));
                        }
                    }
                }
            }
        }
        if let Some((at, tile)) = self.spring_at {
            if now >= at && self.merge == Some(tile) {
                self.merge = None;
                self.spring_at = None;
                effects.push(DragEffect::OpenFolder(tile));
            }
        }
        effects
    }

    /// The next moment something may come due: a dwell, a folder springing
    /// open, the pointer settling over a merge target.
    pub(in crate::ui::start) fn next_deadline(&self) -> Option<Instant> {
        let dwell = self.dwell.map(|dwell| dwell.started + dwell.length);
        let spring = self.spring_at.map(|(at, _)| at);
        [dwell, spring, self.settle_deadline()].into_iter().flatten().min()
    }

    /// The release at `point`: what it does.
    pub(in crate::ui::start) fn release(
        &mut self,
        frame: &DragFrame<'_>,
        point: LogicalPoint,
        now: Instant,
    ) -> DragDrop {
        self.update(frame, point, now);
        self.merge_due_by(now);
        if self.source == DragSource::Resize {
            let (columns, rows) = self.footprint;
            return match &self.plan {
                Some(plan) if !plan.fits() => DragDrop::Refused,
                _ => DragDrop::Resize(Footprint::new(columns, rows)),
            };
        }
        if matches!(self.target, DragTarget::Outside | DragTarget::OffGrid) {
            return DragDrop::Cancel;
        }
        let own_folder = self.source == DragSource::Folder && self.item.page == frame.page;
        if own_folder
            && self.target == DragTarget::Page
            && (self.merge == Some(self.item.index) || self.over_tile == Some(self.item.index))
        {
            return DragDrop::Cancel;
        }
        if self.target == DragTarget::Folder {
            let Some(folder) = frame.folder else {
                return DragDrop::Cancel;
            };
            return DragDrop::IntoFolder {
                folder: folder.index,
                index: Some(self.folder_insert),
            };
        }
        if let Some(tile) = self.merge {
            return DragDrop::Merge(tile);
        }
        let Some(plan) = &self.plan else {
            return DragDrop::Cancel;
        };
        if !plan.fits() {
            return DragDrop::Refused;
        }
        let own = frame
            .cells
            .get(self.item.index)
            .map(|cell| (cell.column, cell.row));
        let unchanged = self.source == DragSource::Page
            && frame.page == self.item.page
            && own == Some(plan.anchor);
        if unchanged {
            return DragDrop::Nothing;
        }
        DragDrop::Place {
            page: frame.page,
            cell: plan.anchor,
        }
    }

    /// Where the lifted tile's box is now, its top-left at the pointer less
    /// the grab.
    pub(in crate::ui::start) fn lifted_rect(&self, size: (f32, f32)) -> LogicalRect {
        let left = (self.pointer.x - self.grab.x).round();
        let top = (self.pointer.y - self.grab.y).round();
        LogicalRect {
            left,
            top,
            right: left + size.0,
            bottom: top + size.1,
        }
    }
}
