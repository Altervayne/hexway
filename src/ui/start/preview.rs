//! What the page shows while it is being arranged, and how it moves. Each
//! tile sits at its cell; during a drag the page shows the other tiles where
//! the drop's plan puts them (the ones it covers pushed aside) and the ghost
//! at the snapped cell, and a size handle shows the tile at the size under
//! the pointer, pushing the same way. When the plan moves, or an edit lands,
//! the tiles whose places changed slide from where the eye last saw them
//! (`motion.reflow`); the open group's tiles slide the same way as the gap a
//! drag aims at moves among them.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::Start;
use super::drag::{DragSource, Spot};
use super::flow::Placed;
use super::geometry::PAGE_BLEED;
use super::motion::ReflowTile;
use super::tiles::{placements, plate_of};
use crate::config::{StartItem, StartPage, TileSize, cell_at, cut_to_rows, first_free, shown_grid};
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
        let lifted_here = drag.item.page == self.page && drag.item.tab.is_none();
        if drag.source == DragSource::Page && lifted_here {
            slots.retain(|slot| slot.item != Some(drag.item.index));
        }
        // A drop planned in a tab is drawn by its panel.
        let Some(plan) = drag.plan.as_ref().filter(|plan| plan.tab.is_none()) else {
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
        let geometry = self.geometry();
        let body = geometry.body;
        let page = self.layout.pages.get(self.page)?;
        let grid = shown_grid(geometry.rows);
        let cells: Vec<_> = page
            .cells
            .iter()
            .map(|cell| cut_to_rows(*cell, grid.rows))
            .filter(|cell| grid.holds(*cell))
            .collect();
        let footprint = TileSize::Medium.cells();
        let anchor = first_free(grid, &cells, footprint)?;
        Some(Placed::from(cell_at(anchor, footprint)).bounds(body.left, body.top))
    }

    /// Where each item of the current page is drawn now, in Start's DIPs.
    pub(super) fn item_places(&self) -> Vec<(usize, LogicalRect)> {
        let body = self.geometry().body;
        self.preview_slots()
            .into_iter()
            .filter_map(|slot| Some((slot.item?, slot.placed.bounds(body.left, body.top))))
            .collect()
    }

    /// Slide the items whose places changed from `before` to where they are
    /// now, on the page or in the tab a panel shows, keyed by their spots.
    pub(super) fn reflow_from(&mut self, before: &[(Spot, LogicalRect)], now: Instant) {
        let moving: Vec<ReflowTile> = self
            .spot_places()
            .into_iter()
            .filter_map(|(item, to)| {
                let from = before.iter().find(|(old, _)| *old == item)?.1;
                (from != to).then_some(ReflowTile { item, group_tile: None, from, to })
            })
            .collect();
        self.motion.start_reflow(moving, now + REFLOW);
    }

    /// Where each tile of the open group is drawn now, by its index there:
    /// during a drag, around the gap where a release would put the tile.
    pub(super) fn group_places(&self) -> Vec<(usize, LogicalRect)> {
        let Some(StartItem::Folder { tiles, .. }) = self.open_folder_item() else {
            return Vec::new();
        };
        self.folder_order(tiles.len())
            .into_iter()
            .enumerate()
            .filter_map(|(slot, entry)| Some((entry?, self.folder_item_rect(slot)?)))
            .collect()
    }

    /// Slide the open group's tiles whose places changed from `before` to
    /// where they are now, as the page's slide; its panel draws again. A
    /// moving layer is never cut, so only a tile from and to slots wholly in
    /// view slides; one from or to a row cut by the body's edge moves at once.
    pub(super) fn reflow_group_from(&mut self, before: &[(usize, LogicalRect)], now: Instant) {
        let after = self.group_places();
        if after == before {
            return;
        }
        self.motion.overlay_changed(false);
        self.motion.end_group_reflow();
        let (Some(open), Some(body)) = (self.arrange.folder, self.folder_body_rect()) else {
            return;
        };
        let group = Spot {
            index: open.index,
            inner: open.inner,
        };
        let shown = |place: LogicalRect| place.top >= body.top + PAGE_BLEED && place.bottom <= body.bottom - PAGE_BLEED;
        let moving: Vec<ReflowTile> = after
            .iter()
            .filter_map(|(index, to)| {
                let from = before.iter().find(|(old, _)| old == index)?.1;
                let slides = from != *to && shown(from) && shown(*to);
                slides.then_some(ReflowTile { item: group, group_tile: Some(*index), from, to: *to })
            })
            .collect();
        self.motion.start_reflow(moving, now + REFLOW);
    }

    /// After an edit landed on the page shown: slide the items that moved,
    /// on the page and in the tabs shown, matched by their records.
    pub(super) fn start_reflow(&mut self, old_page: &StartPage, now: Instant) {
        let before: Vec<(Spot, LogicalRect)> = self
            .resting_places(old_page)
            .into_iter()
            .filter_map(|(record, place)| Some((self.spot_of_record(record)?, place)))
            .collect();
        self.reflow_from(&before, now);
    }
}
