//! Tab panels on Start: which tab each panel shows, the strips as last
//! drawn (what the pointer, the keys and a drag aim at), and where a shown
//! tab's items sit on the page. A panel shows the tab last picked by a click
//! or a key, kept on this PC by the panel's and the tab's ids; a tab that is
//! gone, or one never picked, shows the panel's first tab. A tab switches on
//! a click or a key only, never on hover.

// Submodules.
mod strip;
mod tab_drag;
mod tab_keys;
#[cfg(test)]
mod tab_panel_tests;
#[cfg(test)]
mod tab_rules_tests;
mod tab_preview;
mod tab_targets;
mod text_widths;

// -- Crate Imports --
use super::Start;
use super::drag::{DragSource, Spot};
use super::flow::Placed;
use crate::config::{CellPlacement, Footprint, GridBounds, ItemAddress, PAGE_GRID, StartItem, StartPanel};
use crate::render::LogicalRect;

pub(super) use strip::{
    PILL_HEIGHT, Strip, chevron_box, layout_strip, more_width, pill_width,
};
pub(super) use tab_drag::TabDrag;
use text_widths::TextWidths;

/// What Start keeps of its tab panels.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Panels {
    /// The tab each panel shows, by the panel's id and the tab's.
    pub(super) shown: Vec<(String, String)>,
    /// What `state.ini` held when Start opened.
    pub(super) kept: Vec<(String, String)>,
    /// Each panel's strip as last drawn, by its index on the page.
    pub(super) strips: Vec<(usize, Strip)>,
    /// The panel whose "More tabs" opened the menu that shows.
    pub(super) more_open: Option<usize>,
    /// The strips' words as last measured.
    pub(super) widths: TextWidths,
}

/// The id part of a record name: `a1` for `tab.a1`.
fn id_of(record: &str) -> &str {
    record.split_once('.').map_or(record, |(_, id)| id)
}

impl Start {
    /// The tab panel at `index` on the current page.
    pub(super) fn panel_at(&self, index: usize) -> Option<&StartPanel> {
        match self.current_items().get(index) {
            Some(StartItem::Panel(panel)) => Some(panel),
            _ => None,
        }
    }

    /// The tab `panel` shows: the one last picked, while it is there, else
    /// its first.
    pub(super) fn shown_tab_of(&self, panel: &StartPanel) -> usize {
        let Some((_, tab)) = self
            .panels
            .shown
            .iter()
            .find(|(held, _)| held.eq_ignore_ascii_case(id_of(&panel.record)))
        else {
            return 0;
        };
        panel
            .tabs
            .iter()
            .position(|shown| shown.record.as_deref().is_some_and(|record| id_of(record).eq_ignore_ascii_case(tab)))
            .unwrap_or(0)
    }

    /// The strip of the panel at `index`, as last drawn.
    pub(super) fn strip_of(&self, index: usize) -> Option<&Strip> {
        self.panels.strips.iter().find(|(at, _)| *at == index).map(|(_, strip)| strip)
    }

    /// The tab the panel at `index` shows.
    pub(super) fn shown_tab(&self, index: usize) -> Option<usize> {
        self.panel_at(index).map(|panel| self.shown_tab_of(panel))
    }

    /// The items of the tab the panel at `index` shows, and their cells on
    /// the tab's grid.
    pub(super) fn inner_items(&self, index: usize) -> (&[StartItem], &[CellPlacement]) {
        let shown = self.panel_at(index).and_then(|panel| panel.tabs.get(self.shown_tab_of(panel)));
        shown.map_or((&[], &[]), |tab| (tab.items.as_slice(), tab.cells.as_slice()))
    }

    /// Where the item `inner` of the tab the panel at `index` shows sits,
    /// on the page's own cells under the panel's strip.
    pub(super) fn inner_place(&self, index: usize, inner: usize) -> Option<LogicalRect> {
        let panel = self.item_places().into_iter().find(|(at, _)| *at == index)?.1;
        let cell = *self.inner_items(index).1.get(inner)?;
        let row_below = Placed { row: cell.row + 1, ..Placed::from(cell) };
        Some(row_below.bounds(panel.left, panel.top))
    }

    /// The item `spot` names on the current page.
    pub(super) fn spot_item(&self, spot: Spot) -> Option<&StartItem> {
        match spot.inner {
            None => self.current_items().get(spot.index),
            Some(inner) => self.inner_items(spot.index).0.get(inner),
        }
    }

    /// The cell of the item `spot` names, on the grid it sits on.
    pub(super) fn spot_cell(&self, spot: Spot) -> Option<CellPlacement> {
        match spot.inner {
            None => self.current_cells().get(spot.index).copied(),
            Some(inner) => self.inner_items(spot.index).1.get(inner).copied(),
        }
    }

    /// The grid the item `spot` names sits on: the page's, or its tab's.
    pub(super) fn spot_grid(&self, spot: Spot) -> GridBounds {
        match spot.inner {
            None => PAGE_GRID,
            Some(_) => self.panel_at(spot.index).map_or(PAGE_GRID, StartPanel::grid),
        }
    }

    /// The address of the item `spot` names on the current page.
    pub(super) fn spot_address(&self, spot: Spot) -> Option<ItemAddress> {
        match spot.inner {
            None => self.address_of(spot.index, None),
            Some(inner) => self.inner_address(spot.index, inner, None),
        }
    }

    /// Where the item `spot` names sits now.
    pub(super) fn spot_place(&self, spot: Spot) -> Option<LogicalRect> {
        match spot.inner {
            None => self.item_places().into_iter().find(|(index, _)| *index == spot.index).map(|(_, rect)| rect),
            Some(inner) => self.inner_place(spot.index, inner),
        }
    }

    /// Show tab `tab` of the panel at `index`, remembered for the next
    /// open; whether it changed.
    pub(super) fn show_tab(&mut self, index: usize, tab: usize) -> bool {
        let Some(panel) = self.panel_at(index) else {
            return false;
        };
        if tab >= panel.tabs.len() || self.shown_tab_of(panel) == tab {
            return false;
        }
        let panel_id = id_of(&panel.record).to_ascii_lowercase();
        let tab_id = panel.tabs[tab].record.as_deref().map(|record| id_of(record).to_ascii_lowercase());
        self.panels.shown.retain(|(held, _)| *held != panel_id);
        if let Some(tab_id) = tab_id {
            self.panels.shown.push((panel_id, tab_id));
        }
        self.motion.page_changed_in_place();
        true
    }

    /// Show tab `tab` of the panel `record`, wherever it is: a cancelled
    /// drag's hold put back.
    pub(super) fn show_tab_again(&mut self, record: &str, tab: usize) {
        let panel_id = id_of(record).to_ascii_lowercase();
        let found = self.layout.pages.iter().flat_map(|page| page.items.iter()).find_map(|item| match item {
            StartItem::Panel(panel) if panel.record.eq_ignore_ascii_case(record) => panel.tabs.get(tab),
            _ => None,
        });
        let Some(found) = found else {
            return;
        };
        let tab_id = found.record.as_deref().map(|record| id_of(record).to_ascii_lowercase());
        self.panels.shown.retain(|(held, _)| *held != panel_id);
        if let Some(tab_id) = tab_id {
            self.panels.shown.push((panel_id, tab_id));
        }
        self.motion.page_changed_in_place();
    }

    /// Whether the grip of the panel at `index` is being dragged.
    pub(super) fn resizing_panel(&self, index: usize) -> bool {
        self.arrange.drag.as_ref().is_some_and(|drag| {
            drag.source == DragSource::Resize
                && drag.item.page == self.page
                && drag.item.index == index
                && drag.item.tab.is_none()
        })
    }

    /// While a panel's grip is dragged smaller than a tab's items allow, the
    /// name of the first such tab.
    pub(super) fn resize_blocked_by(&self) -> Option<String> {
        let drag = self.arrange.drag.as_ref().filter(|drag| drag.source == DragSource::Resize)?;
        let panel = self.panel_at(drag.item.index).filter(|_| self.resizing_panel(drag.item.index))?;
        let (columns, rows) = drag.footprint;
        let tab = panel.blocking_tab(Footprint::new(columns, rows))?;
        Some(self.tab_label(&panel.tabs[tab], tab))
    }

    /// Whether a drag's hold on the pill of tab `tab` of the panel at `index`
    /// is done, the pointer still on it: its ring stays closed.
    pub(super) fn pill_hold_done(&self, index: usize, tab: usize) -> bool {
        self.arrange.drag.as_ref().is_some_and(|drag| drag.held_pill == Some((index, tab)))
    }

    /// The tabs each panel showed when Start opened, from `state.ini`.
    pub fn set_open_tabs(&mut self, open: Vec<(String, String)>) {
        self.panels.kept = open.clone();
        self.panels.shown = open;
    }

    /// The tabs to keep in `state.ini` when they changed since Start opened:
    /// one line for each panel there is, on any page.
    pub fn open_tabs_changed(&mut self) -> Option<Vec<(String, String)>> {
        let panels: Vec<&str> = self
            .layout
            .pages
            .iter()
            .flat_map(|page| page.items.iter())
            .filter_map(|item| match item {
                StartItem::Panel(panel) => Some(id_of(&panel.record)),
                _ => None,
            })
            .collect();
        let mut open = self.panels.shown.clone();
        open.retain(|(panel, _)| panels.iter().any(|held| held.eq_ignore_ascii_case(panel)));
        if open == self.panels.kept {
            return None;
        }
        self.panels.kept = open.clone();
        Some(open)
    }
}
