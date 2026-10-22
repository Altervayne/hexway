//! What the tab a panel shows draws while it is being arranged, as the page
//! does: each item at its cell on the tab's own grid; during a drag planned
//! in that tab the items the drop covers where it pushes them and the ghost
//! at the cell the item snaps to, the lifted item gone from its place; and
//! while an item's size handle is dragged, a tile at the size asked for.
//! Where every item sits, on the page and in the tabs shown, keys the slide
//! of the items that move (`preview`).

// -- Crate Imports --
use crate::config::{StartItem, StartPage, StartTab, cell_at};
use crate::render::LogicalRect;
use crate::ui::start::Start;
use crate::ui::start::drag::{DragSource, Spot};
use crate::ui::start::flow::Placed;
use crate::ui::start::geometry::StartGeometry;
use crate::ui::start::preview::PreviewSlot;
use crate::ui::start::tiles::{placements, plate_of};

impl Start {
    /// The slots of `tab`, tab `shown` of the panel at `index` on the page
    /// (none for a panel drawn away from the page), on the tab's grid.
    pub(in crate::ui::start) fn tab_slots(&self, index: Option<usize>, tab: &StartTab, shown: usize) -> Vec<PreviewSlot> {
        let mut slots: Vec<PreviewSlot> = tab
            .items
            .iter()
            .zip(&tab.cells)
            .enumerate()
            .map(|(inner, (item, cell))| PreviewSlot {
                item: Some(inner),
                placed: Placed::from(*cell),
                size: plate_of(item),
                pushed: false,
            })
            .collect();
        let (Some(index), Some(drag)) = (index, self.arrange.drag.as_ref()) else {
            return slots;
        };
        let lifted = drag.lifted_inner(self.page, index, shown);
        if drag.source == DragSource::Page && lifted.is_some() {
            slots.retain(|slot| slot.item != lifted);
        }
        let Some(plan) = drag.plan.as_ref().filter(|plan| plan.tab == Some((index, shown))) else {
            return slots;
        };
        for (inner, cell) in plan.cells.iter().flatten() {
            if let Some(slot) = slots.iter_mut().find(|slot| slot.item == Some(*inner)) {
                slot.pushed = Placed::from(*cell) != slot.placed;
                slot.placed = Placed::from(*cell);
            }
        }
        let ghost = Placed::from(cell_at(plan.anchor, drag.footprint));
        match drag.source {
            // A group or a label stays at its own size under the ghost of
            // the footprint asked for, which the page draws with its readout.
            DragSource::Resize if drag.freeform.is_some() => {}
            DragSource::Resize => {
                if let Some(slot) = slots.iter_mut().find(|slot| lifted.is_some() && slot.item == lifted) {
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

    /// Where each item is drawn now, the page's and those of the tab each
    /// panel shows, by their spots, in Start's DIPs.
    pub(in crate::ui::start) fn spot_places(&self) -> Vec<(Spot, LogicalRect)> {
        let mut places = Vec::new();
        for (index, place) in self.item_places() {
            places.push((Spot::page(index), place));
            let Some(panel) = self.panel_at(index) else {
                continue;
            };
            let shown = self.shown_tab_of(panel);
            let Some(tab) = panel.tabs.get(shown) else {
                continue;
            };
            for slot in self.tab_slots(Some(index), tab, shown) {
                if let Some(inner) = slot.item {
                    let rect = Placed { row: slot.placed.row + 1, ..slot.placed }.bounds(place.left, place.top);
                    places.push((Spot { index, inner: Some(inner) }, rect));
                }
            }
        }
        places
    }

    /// Where the items of `page` rest, the page's and those of the tab each
    /// panel shows, by their records.
    pub(in crate::ui::start) fn resting_places<'a>(&self, page: &'a StartPage) -> Vec<(&'a str, LogicalRect)> {
        let body = StartGeometry::of(self.size).body;
        let mut places = Vec::new();
        for (item, placed) in page.items.iter().zip(placements(page)) {
            let place = placed.bounds(body.left, body.top);
            if let Some(record) = item.record() {
                places.push((record, place));
            }
            let StartItem::Panel(panel) = item else {
                continue;
            };
            let Some(tab) = panel.tabs.get(self.shown_tab_of(panel)) else {
                continue;
            };
            for (inner, cell) in tab.items.iter().zip(&tab.cells) {
                let rect = Placed { row: cell.row + 1, ..Placed::from(*cell) }.bounds(place.left, place.top);
                if let Some(record) = inner.record() {
                    places.push((record, rect));
                }
            }
        }
        places
    }

    /// Where the item with `record` sits on the current page: on it, or in
    /// the tab a panel there shows.
    pub(in crate::ui::start) fn spot_of_record(&self, record: &str) -> Option<Spot> {
        let named = |item: &StartItem| item.record().is_some_and(|own| own.eq_ignore_ascii_case(record));
        self.current_items().iter().enumerate().find_map(|(index, item)| {
            if named(item) {
                return Some(Spot::page(index));
            }
            let inner = self.inner_items(index).0.iter().position(named)?;
            Some(Spot { index, inner: Some(inner) })
        })
    }
}
