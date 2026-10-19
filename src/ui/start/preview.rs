//! What the page shows while it is being arranged, and how it moves. Each
//! tile sits at its cell; during a drag the page shows the other tiles where
//! the drop's plan puts them (the ones it covers pushed aside) and the ghost
//! at the snapped cell, and a size handle shows the tile at the size under
//! the pointer, pushing the same way. When the plan moves, or an edit lands,
//! the tiles whose places changed slide from where the eye last saw them
//! (`motion.reflow`).

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::Start;
use super::drag::DragSource;
use super::flow::Placed;
use super::geometry::StartGeometry;
use super::motion::ReflowTile;
use super::tiles::{placements, plate_of};
use crate::config::{StartPage, TileSize, cell_at, first_free, on_grid};
use crate::render::LogicalRect;

/// How long a reflow takes.
pub(super) const REFLOW: Duration = Duration::from_millis(150);

/// One slot the page draws: an item by its index on the page, or the ghost.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PreviewSlot {
    pub(super) item: Option<usize>,
    pub(super) placed: Placed,
    /// The size whose plate its outlines take.
    pub(super) size: TileSize,
    /// The drop's plan moves it from its own cell.
    pub(super) pushed: bool,
}

impl Start {
    /// The current page's slots as drawn now.
    pub(super) fn preview_slots(&self) -> Vec<PreviewSlot> {
        let Some(page) = self.layout.pages.get(self.page) else {
            return Vec::new();
        };
        let mut slots: Vec<PreviewSlot> = page
            .items
            .iter()
            .zip(placements(page))
            .enumerate()
            .map(|(index, (item, placed))| PreviewSlot {
                item: Some(index),
                placed,
                size: plate_of(item),
                pushed: false,
            })
            .collect();
        let Some(drag) = &self.arrange.drag else {
            return slots;
        };
        let lifted_here = drag.item.page == self.page;
        if drag.source == DragSource::Page && lifted_here {
            slots.retain(|slot| slot.item != Some(drag.item.index));
        }
        let Some(plan) = &drag.plan else {
            return slots;
        };
        for (index, cell) in plan.cells.iter().flatten() {
            if let Some(slot) = slots.iter_mut().find(|slot| slot.item == Some(*index)) {
                slot.pushed = Placed::from(*cell) != slot.placed;
                slot.placed = Placed::from(*cell);
            }
        }
        let ghost = Placed::from(cell_at(plan.anchor, drag.footprint));
        match drag.source {
            // A group or a label stays drawn at its own size under the ghost
            // of the footprint asked for, which the page draws with its
            // readout.
            DragSource::Resize if drag.freeform.is_some() => {}
            DragSource::Resize => {
                let resized = slots
                    .iter_mut()
                    .find(|slot| lifted_here && slot.item == Some(drag.item.index));
                if let Some(slot) = resized {
                    slot.placed = ghost;
                    slot.size = drag.size;
                }
            }
            DragSource::Page | DragSource::Folder => slots.push(PreviewSlot {
                item: None,
                placed: ghost,
                size: drag.size,
                pushed: false,
            }),
        }
        slots
    }

    /// Where edit mode's "+ Add" tile sits: a medium tile at the page's
    /// first free cell, where a tile added from it lands, when nothing is
    /// being dragged.
    pub(super) fn add_tile_place(&self) -> Option<LogicalRect> {
        let quiet = self.arrange.drag.is_none() && self.arrange.folder.is_none();
        if !self.arrange.editing || !quiet || self.in_results() || self.arrange.all_apps.is_some() {
            return None;
        }
        let body = StartGeometry::of(self.size).body;
        let page = self.layout.pages.get(self.page)?;
        let cells: Vec<_> = page.cells.iter().copied().filter(|cell| on_grid(*cell)).collect();
        let footprint = TileSize::Medium.cells();
        let anchor = first_free(&cells, footprint)?;
        Some(Placed::from(cell_at(anchor, footprint)).bounds(body.left, body.top))
    }

    /// Where each item of the current page is drawn now, in Start's DIPs.
    pub(super) fn item_places(&self) -> Vec<(usize, LogicalRect)> {
        let body = StartGeometry::of(self.size).body;
        self.preview_slots()
            .into_iter()
            .filter_map(|slot| Some((slot.item?, slot.placed.bounds(body.left, body.top))))
            .collect()
    }

    /// Slide the items whose places changed from `before` to where they are
    /// now, keyed by their index on the page.
    pub(super) fn reflow_from(&mut self, before: &[(usize, LogicalRect)], now: Instant) {
        let moving: Vec<ReflowTile> = self
            .item_places()
            .into_iter()
            .filter_map(|(item, to)| {
                let from = before.iter().find(|(old, _)| *old == item)?.1;
                (from != to).then_some(ReflowTile { item, from, to })
            })
            .collect();
        self.motion.start_reflow(moving, now + REFLOW);
    }

    /// After an edit landed on the page shown: slide the tiles that moved,
    /// matched by their records.
    pub(super) fn start_reflow(&mut self, old_page: &StartPage, now: Instant) {
        let body = StartGeometry::of(self.size).body;
        let old_places = placements(old_page);
        let items = self.current_items().to_vec();
        let before: Vec<(usize, LogicalRect)> = old_page
            .items
            .iter()
            .zip(old_places)
            .filter_map(|(item, placed)| {
                let record = item.record()?;
                let index = items.iter().position(|new| {
                    new.record()
                        .is_some_and(|new| new.eq_ignore_ascii_case(record))
                })?;
                Some((index, placed.bounds(body.left, body.top)))
            })
            .collect();
        self.reflow_from(&before, now);
    }
}
