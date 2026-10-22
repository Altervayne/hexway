//! A setup file's tab panels and their tabs, under the pages its import
//! wrote, before the items that sit in them. A panel names a page only and a
//! tab names a panel only; one that names anything else, or what the file
//! does not hold, stays out, with everything that sits in it. A panel's size
//! is written as its class reads it, held inside its bounds, and a tab's
//! name through the tabs' normalization. The grid each tab gives its items is
//! kept, so a cell an item names in a tab is checked against that grid.

// -- Std Imports --
use std::collections::HashMap;

// -- Crate Imports --
use super::import::{ImportPlan, LeftOut};
use super::import_records::{Map, insert, lines_of};
use crate::config::ini::{IniDocument, IniSection};
use crate::config::start::{
    Footprint, GridBounds, IdDrawer, PAGE_GRID, PANEL_FOOTPRINTS, normalize_tab_name, tab_grid,
};
use crate::config::cell_at;

/// The grid each imported tab gives its items, by the tab's section in the
/// file, in lower case.
pub(super) type TabGrids = HashMap<String, GridBounds>;

/// Whether the section `value` names is of `class`, such as `page.`.
pub(super) fn is_of(value: &str, classes: &[&str]) -> bool {
    let lower = value.trim().to_ascii_lowercase();
    classes.iter().any(|class| lower.starts_with(class))
}

/// The file's sections of `class`, such as `tab.`, in file order.
pub(super) fn of_class<'a>(document: &'a IniDocument, class: &str) -> Vec<&'a IniSection> {
    document
        .sections()
        .iter()
        .filter(|section| section.name.to_ascii_lowercase().starts_with(class))
        .collect()
}

/// Plan the file's panels, then their tabs, into `plan`; the grid each tab
/// planned gives its items.
pub(super) fn plan_panels(
    document: &IniDocument,
    ids: &mut IdDrawer<'_>,
    map: &mut Map,
    plan: &mut ImportPlan,
) -> TabGrids {
    let mut sizes: HashMap<String, Footprint> = HashMap::new();
    for container in of_class(document, "container.") {
        let fresh = format!("container.{}", ids.draw());
        let size = container.entry("size").and_then(|entry| PANEL_FOOTPRINTS.read(&entry.value));
        let held = size.unwrap_or(PANEL_FOOTPRINTS.default);
        let fits = cell_fits(container, held, PAGE_GRID);
        let rewrite = |key: &str, value: &str| -> Option<Option<String>> {
            match key {
                "parent" if is_of(value, &["page."]) => Some(Some(map.get(value)?)),
                "parent" => None,
                "col" | "row" if !fits => Some(None),
                "size" => Some(size.map(|size| PANEL_FOOTPRINTS.written(size))),
                _ => Some(Some(value.to_owned())),
            }
        };
        match lines_of(container, &fresh, map, plan, &rewrite) {
            Some(lines) => {
                map.put(&container.name, fresh.clone());
                sizes.insert(container.name.to_ascii_lowercase(), held);
                plan.operations.push(insert(&fresh, lines));
            }
            None => plan.leave_out(LeftOut::Unresolved, 1),
        }
    }
    let mut grids = TabGrids::new();
    for tab in of_class(document, "tab.") {
        let fresh = format!("tab.{}", ids.draw());
        let size = tab
            .entry("parent")
            .and_then(|entry| sizes.get(&entry.value.trim().to_ascii_lowercase()))
            .copied();
        let rewrite = |key: &str, value: &str| -> Option<Option<String>> {
            match key {
                "parent" if is_of(value, &["container."]) => Some(Some(map.get(value)?)),
                "parent" => None,
                "name" => Some(Some(normalize_tab_name(value)).filter(|name| !name.is_empty())),
                _ => Some(Some(value.to_owned())),
            }
        };
        match lines_of(tab, &fresh, map, plan, &rewrite) {
            Some(lines) => {
                map.put(&tab.name, fresh.clone());
                if let Some(size) = size {
                    grids.insert(tab.name.to_ascii_lowercase(), tab_grid(size));
                }
                plan.operations.push(insert(&fresh, lines));
            }
            None => plan.leave_out(LeftOut::Unresolved, 1),
        }
    }
    grids
}

/// The grid an item of the file sits on: its tab's, when its parent is a
/// tab the import planned, else a page's.
pub(super) fn grid_of(section: &IniSection, grids: &TabGrids) -> GridBounds {
    section
        .entry("parent")
        .and_then(|entry| grids.get(&entry.value.trim().to_ascii_lowercase()))
        .copied()
        .unwrap_or(PAGE_GRID)
}

/// Whether `section` names a cell its item fits `grid` at: both `col` and
/// `row`, whole numbers, at `footprint`. A cell that does not is left out of
/// the import, so the item takes the first free place.
pub(super) fn cell_fits(section: &IniSection, footprint: Footprint, grid: GridBounds) -> bool {
    let number = |key: &str| {
        section
            .entry(key)
            .and_then(|entry| entry.value.trim().parse::<u32>().ok())
    };
    match (number("col"), number("row")) {
        (Some(column), Some(row)) => grid.holds(cell_at((column, row), footprint.cells())),
        _ => false,
    }
}
