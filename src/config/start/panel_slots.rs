//! A tab panel's tabs as their records place them, for both the layout
//! Start shows and the tree the edits run on, so a cell Start shows in a tab
//! is the cell an edit writes. Each tab's children take their cells on the
//! tab's grid (`grid`); one a tab has no room for leaves the tab and joins
//! the page, so nothing is hidden. A panel with no usable tab shows one with
//! no record.

// -- Crate Imports --
use super::StartRecords;
use super::flow::CellPlacement;
use super::grid::{Wanted, resolve_cells};
use super::layout::StartItem;
use super::layout_records::TileParent;
use super::layout_slots::{Slot, grid_slots, in_order};
use super::panel::{ContainerRecord, TabRecord, tab_grid};
use crate::config::config_file::LauncherEntry;

/// One tab of a panel: its record (none for the tab a panel with no usable
/// one shows), and its children in order, each shown one with its cell on
/// the tab's grid.
pub(in crate::config) struct TabSlots {
    pub(in crate::config) record: Option<TabRecord>,
    pub(in crate::config) slots: Vec<(Slot<StartItem>, Option<CellPlacement>)>,
}

/// How many items the tabs of the panels shown had no room for, now on
/// their pages: what reading the layout moved out of a tab.
pub(in crate::config) fn evicted_count(records: &StartRecords, launchers: &[LauncherEntry]) -> usize {
    if !records.has_layout {
        return 0;
    }
    records
        .containers
        .iter()
        .filter(|container| records.pages.iter().any(|page| page.id == container.page))
        .map(|container| panel_tabs(records, container, launchers).1.len())
        .sum()
}

/// The tabs of `container`, in order, and the children its tabs had no
/// room for, in tab order then in order.
pub(in crate::config) fn panel_tabs(
    records: &StartRecords,
    container: &ContainerRecord,
    launchers: &[LauncherEntry],
) -> (Vec<TabSlots>, Vec<Slot<StartItem>>) {
    let grid = tab_grid(container.size);
    let written: Vec<&TabRecord> = records
        .tabs
        .iter()
        .filter(|tab| tab.container == container.id)
        .collect();
    let mut tabs: Vec<TabSlots> = Vec::new();
    let mut evicted = Vec::new();
    for tab in in_order(&written, |tab| tab.order) {
        let parent = TileParent::Tab(tab.id.clone());
        // A tab never holds a panel, so nothing leaves it through here.
        let slots = grid_slots(records, &parent, launchers, &mut Vec::new());
        let wanted: Vec<Wanted> = slots
            .iter()
            .filter_map(|(slot, cell)| match slot {
                Slot::Shown(item) => Some(Wanted {
                    footprint: item.footprint(),
                    cell: *cell,
                    yields: matches!(item, StartItem::Tile(tile) if tile.locked),
                }),
                Slot::Hidden { .. } => None,
            })
            .collect();
        let mut cells = resolve_cells(grid, &wanted).0.into_iter();
        let mut kept = Vec::with_capacity(slots.len());
        for (slot, _) in slots {
            match slot {
                Slot::Hidden { record } => kept.push((Slot::Hidden { record }, None)),
                Slot::Shown(item) => match cells.next().flatten() {
                    Some(cell) => kept.push((Slot::Shown(item), Some(cell))),
                    None => evicted.push(Slot::Shown(item)),
                },
            }
        }
        tabs.push(TabSlots {
            record: Some((*tab).clone()),
            slots: kept,
        });
    }
    if tabs.is_empty() {
        tabs.push(TabSlots {
            record: None,
            slots: Vec::new(),
        });
    }
    (tabs, evicted)
}
