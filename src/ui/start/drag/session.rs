//! A lifted tile from start to end: lifting it, routing each move (into the
//! open folder, onto the page or beside Start for a page flip, or outside),
//! firing the dwells as their deadlines pass, and the release. A release
//! outside Start or off the grid cancels and never unpins; a tile dropped back
//! on its own folder changes nothing; a pending insertion is taken by the
//! release that rests in its zone.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::aim::is_folder;
use super::{
    DragEffect, DragFrame, DragSession, DragSource, DragTarget, DwellZone, SETTLE, SPRING_OPEN,
};
use crate::config::{ItemAddress, TileSize};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::start::flow::PITCH;

/// What a release does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::start) enum DragDrop {
    /// Dropped where it started.
    Nothing,
    /// Outside, off the grid, or back on its own folder: it flies home.
    Cancel,
    /// To this index of this page, counted without the tile.
    Move {
        page: usize,
        index: usize,
    },
    /// Into the folder at this page index, at this index among its tiles.
    IntoFolder {
        folder: usize,
        index: Option<usize>,
    },
    /// Onto the middle of the tile at this page index.
    Merge(usize),
    Resize(TileSize),
}

impl DragSession {
    /// Lift `item`, whose box is `origin`, held at `point`.
    pub(in crate::ui::start) fn begin(
        source: DragSource,
        item: ItemAddress,
        is_folder: bool,
        size: TileSize,
        origin: LogicalRect,
        point: LogicalPoint,
        page_item_count: usize,
    ) -> DragSession {
        let insert_index = match source {
            DragSource::Page | DragSource::Resize => item.index,
            DragSource::Folder => page_item_count,
        };
        DragSession {
            source,
            is_folder,
            item,
            size,
            origin,
            grab: LogicalPoint {
                x: point.x - origin.left,
                y: point.y - origin.top,
            },
            pointer: point,
            insert_index,
            target: DragTarget::Page,
            dwell: None,
            merge: None,
            spring_at: None,
            pending: None,
            aim: None,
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
        if self.source == DragSource::Resize {
            let size = self.resized(point);
            let changed = size != self.size;
            self.size = size;
            return if changed {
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
                self.pending = None;
                return effects;
            }
            effects.push(DragEffect::CloseFolder);
        }
        if !inside && !DragSession::is_beside(frame, point) {
            self.target = DragTarget::Outside;
            self.over_tile = None;
            self.clear_dwell(false);
            return effects;
        }
        self.aim_page(frame, point, now);
        effects
    }

    /// Aim again where the pointer rests, after what is under it changed (a
    /// reflow's memory lapsed, a page flipped, a folder opened). The merge
    /// ring and the dwells follow what is there now; a pending insertion
    /// changes only when the pointer moves, so a still pointer never keeps
    /// reflowing the page.
    pub(in crate::ui::start) fn aim_in_place(
        &mut self,
        frame: &DragFrame<'_>,
        now: Instant,
    ) -> Vec<DragEffect> {
        let pending = self.pending;
        let effects = self.update(frame, self.pointer, now);
        self.pending = pending;
        effects
    }

    /// Fire whatever came due by `now`: a settled insertion, a dwell, a
    /// folder springing open.
    pub(in crate::ui::start) fn advance(
        &mut self,
        frame: &DragFrame<'_>,
        now: Instant,
    ) -> Vec<DragEffect> {
        let mut effects = Vec::new();
        if self.aim.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.aim = None;
            effects.push(DragEffect::MemoryExpired);
        }
        if let Some(pending) = self.pending {
            if now >= pending.since + SETTLE {
                self.apply_insertion(frame, pending.index, now);
                effects.push(DragEffect::Reflowed);
            }
        }
        if let Some(dwell) = self.dwell {
            if now >= dwell.started + dwell.length {
                self.dwell = None;
                match dwell.zone {
                    DwellZone::Dot(page) => {
                        effects.push(DragEffect::GoToPage { page, at_end: true })
                    }
                    DwellZone::LeftEdge if frame.page > 0 => effects.push(DragEffect::GoToPage {
                        page: frame.page - 1,
                        at_end: true,
                    }),
                    DwellZone::LeftEdge => {}
                    DwellZone::RightEdge { new_page: true } => {
                        self.added_page = true;
                        effects.push(DragEffect::AddPage);
                    }
                    DwellZone::RightEdge { new_page: false } => {
                        effects.push(DragEffect::GoToPage {
                            page: frame.page + 1,
                            at_end: false,
                        })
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

    /// The next moment something may come due.
    pub(in crate::ui::start) fn next_deadline(&self) -> Option<Instant> {
        let settle = self.pending.map(|pending| pending.since + SETTLE);
        let dwell = self.dwell.map(|dwell| dwell.started + dwell.length);
        let spring = self.spring_at.map(|(at, _)| at);
        let memory = self.aim.as_ref().map(|(_, until)| *until);
        [settle, dwell, spring, memory].into_iter().flatten().min()
    }

    /// The release at `point`: what it does.
    pub(in crate::ui::start) fn release(
        &mut self,
        frame: &DragFrame<'_>,
        point: LogicalPoint,
        now: Instant,
    ) -> DragDrop {
        self.update(frame, point, now);
        if self.source == DragSource::Resize {
            return DragDrop::Resize(self.size);
        }
        if let Some(pending) = self.pending.take() {
            self.insert_index = pending.index;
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
        let unchanged = self.source == DragSource::Page
            && frame.page == self.item.page
            && self.insert_index == self.item.index;
        if unchanged {
            return DragDrop::Nothing;
        }
        DragDrop::Move {
            page: frame.page,
            index: self.insert_index,
        }
    }

    /// The size the pointer asks for, dragging a size handle: the cells under
    /// it, rounded, read as the nearest size.
    fn resized(&self, point: LogicalPoint) -> TileSize {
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
