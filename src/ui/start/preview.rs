//! What the page shows while it is being arranged, and how it moves. During
//! a drag the page shows the other tiles with the ghost at the insertion (the
//! ghost hides off the grid but keeps its slot, so nothing reflows); a size
//! handle shows the tile at the size under the pointer. When an insertion
//! settles, or an edit lands, the tiles whose places changed slide from where
//! the eye last saw them (`motion.reflow`): tiles before the insertion never
//! move.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::Start;
use super::drag::DragSource;
use super::flow::{Placed, flow, footprints};
use super::geometry::StartGeometry;
use super::motion::ReflowTile;
use crate::config::{GRID_COLUMNS, StartPage, TileSize};
use crate::render::LogicalRect;

/// How long a reflow takes.
pub(super) const REFLOW: Duration = Duration::from_millis(150);

/// One slot the page draws: an item by its index on the page, or the ghost.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PreviewSlot {
    pub(super) item: Option<usize>,
    pub(super) placed: Placed,
    pub(super) size: TileSize,
}

impl Start {
    /// The current page's slots as drawn now.
    pub(super) fn preview_slots(&self) -> Vec<PreviewSlot> {
        let items = self.current_items();
        let mut order: Vec<(Option<usize>, TileSize)> = items
            .iter()
            .enumerate()
            .map(|(index, item)| (Some(index), item.size()))
            .collect();
        if let Some(drag) = &self.arrange.drag {
            match drag.source {
                DragSource::Resize if drag.item.page == self.page => {
                    if let Some(slot) = order.get_mut(drag.item.index) {
                        slot.1 = drag.size;
                    }
                }
                DragSource::Resize => {}
                DragSource::Page | DragSource::Folder => {
                    if drag.source == DragSource::Page && drag.item.page == self.page {
                        order.retain(|(index, _)| *index != Some(drag.item.index));
                    }
                    let at = drag.insert_index.min(order.len());
                    order.insert(at, (None, drag.size));
                }
            }
        }
        let placed = flow(
            &footprints(order.iter().map(|(_, size)| *size)),
            GRID_COLUMNS,
        );
        order
            .into_iter()
            .zip(placed)
            .map(|((item, size), placed)| PreviewSlot { item, placed, size })
            .collect()
    }

    /// Where edit mode's "+ Add" tile sits: a medium tile after the page's
    /// last, when the page has room and nothing is being dragged.
    pub(super) fn add_tile_place(&self) -> Option<LogicalRect> {
        let quiet = self.arrange.drag.is_none() && self.arrange.folder.is_none();
        if !self.arrange.editing || !quiet || self.in_results() || self.arrange.all_apps.is_some() {
            return None;
        }
        let body = StartGeometry::of(self.size).body;
        let sizes = self
            .current_items()
            .iter()
            .map(|item| item.size())
            .chain([TileSize::Medium]);
        let placed = flow(&footprints(sizes), GRID_COLUMNS);
        let bounds = placed.last()?.bounds(body.left, body.top);
        (bounds.bottom <= body.bottom).then_some(bounds)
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
        let old_places = flow(
            &footprints(old_page.items.iter().map(|item| item.size())),
            GRID_COLUMNS,
        );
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
