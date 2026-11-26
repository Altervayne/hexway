//! A lifted tile from start to end: lifting it, routing each move (into the
//! open folder, onto the page or beside Start for a page flip, or outside),
//! and firing the dwells. Its release (`session_release`): on another page's
//! dot it goes there; outside Start or off the grid it cancels and never
//! unpins; back on its own folder or its own cell it changes nothing; a drop
//! the page has no room for is refused, and the tile flies home.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::aim::{distance, is_folder};
use super::{
    DragEffect, DragFrame, DragSession, DragSource, DragTarget, DwellZone, SPRING_OPEN, STILL_DISTANCE,
};
use crate::config::{ItemAddress, TileSize};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::start::tiles::plate_size;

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
            panel: false,
            freeform: None,
            settle: (point, now),
            settled: false,
            merge_page: item.page,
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
            switched_from: None,
            held_pill: None,
        }
    }

    /// The pointer moved to `point` at `now`.
    pub(in crate::ui::start) fn update(
        &mut self,
        frame: &DragFrame<'_>,
        point: LogicalPoint,
        now: Instant,
    ) -> Vec<DragEffect> {
        let effects = self.route(frame, point, now);
        // A pill's hold stays done only while the pointer stays on that pill.
        if !matches!(self.target, DragTarget::Pill { panel, tab } if self.held_pill == Some((panel, tab))) {
            self.held_pill = None;
        }
        effects
    }

    /// Aim where `point` is, inside Start, beside it or outside it.
    fn route(&mut self, frame: &DragFrame<'_>, point: LogicalPoint, now: Instant) -> Vec<DragEffect> {
        self.pointer = point;
        if distance(point, self.settle.0) > STILL_DISTANCE {
            self.settle = (point, now);
            self.settled = false;
        }
        self.settle_by(now);
        if self.source == DragSource::Resize {
            let (cell, grid) = self.resized_place(frame);
            match self.freeform {
                Some(bounds) => {
                    self.footprint = self.resized_cells(point, bounds, cell.unwrap_or((0, 0)), grid);
                    self.size = plate_size(self.footprint, None);
                }
                None => {
                    self.size = self.resized(point);
                    self.footprint = self.size.cells();
                }
            }
            // Grown, it pushes from its own anchor, shifted inward at the
            // edge of its grid, the page's or its tab's.
            let anchor = cell.map(|cell| grid.kept_inside(cell, self.footprint));
            let changed = match self.item.tab {
                Some(_) => self.replan_in_tab(frame, anchor),
                None => self.replan(frame, anchor),
            };
            return if changed {
                vec![DragEffect::Reflowed]
            } else {
                Vec::new()
            };
        }
        // Every way below sets the target; the folder's aim reads the last one
        // first, to keep the slot it aims at.
        let mut effects = Vec::new();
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
                    DwellZone::Dot(page) => effects.push(DragEffect::GoToPage(page)),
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
                    DwellZone::Pill { panel, tab } => {
                        self.held_pill = Some((panel, tab));
                        effects.push(DragEffect::ShowTab { panel, tab });
                    }
                    DwellZone::Merge(tile) => {
                        self.merge = Some(tile);
                        let own = self.source == DragSource::Folder && self.from(frame, tile);
                        if is_folder(frame, tile) && !own {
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
