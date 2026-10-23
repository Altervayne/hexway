//! One item of an edited tree as store operations: a node with no record
//! inserted with every structural key, a kept record changed only where it
//! differs. A folder writes its tiles under it, in order, and a tab panel
//! its tabs and their children; a group's size is written as a token
//! whenever one has its footprint, a label's and a panel's always as columns
//! by rows.

// -- Crate Imports --
use super::diff::{Grid, Place, Sections, grid_operations, insert, old_nodes};
use super::diff_fields::{align_change, appearance_changes, name_change, placement_changes};
use super::tree::{FolderNode, LabelNode, Node, NodeId, PanelNode, TileNode, Tree};
use crate::config::settings::StoreOperation;
use crate::config::start::footprint::{GROUP_FOOTPRINTS, LABEL_FOOTPRINTS, PANEL_FOOTPRINTS};
use crate::config::start::panel::tab_grid;

pub(super) fn folder_operations(
    before: &Tree,
    folder: &FolderNode,
    place: Place<'_>,
    ids: &mut Sections<'_, '_>,
    kept: &mut Vec<String>,
    operations: &mut Vec<StoreOperation>,
) {
    let section = ids.section(&folder.id, "folder");
    kept.push(section.clone());
    match &folder.stored {
        None => {
            let mut lines = vec![
                format!("[{section}]"),
                format!("parent = {}", place.parent),
            ];
            lines.extend(place.order.map(|order| format!("order = {order}")));
            lines.extend(cell_lines(place));
            lines.push(format!("size = {}", GROUP_FOOTPRINTS.written(folder.size)));
            if let Some(name) = &folder.name {
                lines.push(format!("name = {name}"));
            }
            operations.push(insert(&section, lines));
        }
        Some(stored) => {
            let size = (folder.size, GROUP_FOOTPRINTS.written(folder.size));
            placement_changes(&section, stored, place, size, operations);
            name_change(&section, "name", stored, folder.name.as_ref(), operations);
        }
    }
    let old_children: Option<Vec<&NodeId>> = old_nodes(before).find_map(|child| match child {
        Node::Folder(old) if old.id == folder.id => Some(old.children.iter().map(|tile| &tile.id).collect()),
        _ => None,
    });
    let new_children: Vec<&NodeId> = folder.children.iter().map(|tile| &tile.id).collect();
    let touched = old_children.as_ref() != Some(&new_children);
    for (index, tile) in folder.children.iter().enumerate() {
        let place = Place {
            parent: &section,
            order: Some(index as u32 + 1),
            touched,
            cell: None,
        };
        tile_operations(tile, place, ids, kept, operations);
    }
}

pub(super) fn tile_operations(
    tile: &TileNode,
    place: Place<'_>,
    ids: &mut Sections<'_, '_>,
    kept: &mut Vec<String>,
    operations: &mut Vec<StoreOperation>,
) {
    let section = ids.section(&tile.id, "tile");
    kept.push(section.clone());
    match &tile.stored {
        None => {
            let mut lines = vec![
                format!("[{section}]"),
                format!("parent = {}", place.parent),
            ];
            lines.extend(place.order.map(|order| format!("order = {order}")));
            lines.extend(cell_lines(place));
            lines.push(format!("size = {}", tile.size.token()));
            if let Some(target) = &tile.target {
                lines.push(format!("target = {}", target.to_text()));
            }
            if let Some(path) = &tile.target_path {
                lines.push(format!("target_path = {path}"));
            }
            if let Some(name) = &tile.name {
                lines.push(format!("label = {name}"));
            }
            for (key, value) in tile.appearance.entries() {
                lines.push(format!("{key} = {value}"));
            }
            operations.push(insert(&section, lines));
        }
        Some(stored) => {
            let size = (tile.size.footprint(), tile.size.token().to_owned());
            placement_changes(&section, stored, place, size, operations);
            name_change(&section, "label", stored, tile.name.as_ref(), operations);
            appearance_changes(&section, stored, tile, operations);
        }
    }
}

pub(super) fn label_operations(
    label: &LabelNode,
    place: Place<'_>,
    ids: &mut Sections<'_, '_>,
    kept: &mut Vec<String>,
    operations: &mut Vec<StoreOperation>,
) {
    let section = ids.section(&label.id, "label");
    kept.push(section.clone());
    match &label.stored {
        None => {
            let mut lines = vec![
                format!("[{section}]"),
                format!("parent = {}", place.parent),
            ];
            lines.extend(place.order.map(|order| format!("order = {order}")));
            lines.extend(cell_lines(place));
            lines.push(format!("size = {}", LABEL_FOOTPRINTS.written(label.size)));
            if let Some(text) = &label.text {
                lines.push(format!("text = {text}"));
            }
            lines.push(format!("align = {}", label.align.token()));
            operations.push(insert(&section, lines));
        }
        Some(stored) => {
            let size = (label.size, LABEL_FOOTPRINTS.written(label.size));
            placement_changes(&section, stored, place, size, operations);
            name_change(&section, "text", stored, label.text.as_ref(), operations);
            align_change(&section, stored, label.align, operations);
        }
    }
}

/// A tab panel's record, then each tab's, then each tab's children on its
/// grid. Tabs are renumbered 1..n when the panel's tabs changed.
pub(super) fn panel_operations(
    before: &Tree,
    panel: &PanelNode,
    place: Place<'_>,
    ids: &mut Sections<'_, '_>,
    kept: &mut Vec<String>,
    operations: &mut Vec<StoreOperation>,
) {
    let section = ids.section(&panel.id, "container");
    kept.push(section.clone());
    match &panel.stored {
        None => {
            let mut lines = vec![
                format!("[{section}]"),
                format!("parent = {}", place.parent),
            ];
            lines.extend(place.order.map(|order| format!("order = {order}")));
            lines.extend(cell_lines(place));
            lines.push(format!("size = {}", PANEL_FOOTPRINTS.written(panel.size)));
            operations.push(insert(&section, lines));
        }
        Some(stored) => {
            let size = (panel.size, PANEL_FOOTPRINTS.written(panel.size));
            placement_changes(&section, stored, place, size, operations);
        }
    }
    let old_tabs = old_nodes(before).find_map(|node| match node {
        Node::Panel(old) if old.id == panel.id => Some(&old.tabs),
        _ => None,
    });
    let old_ids = old_tabs.map(|tabs| tabs.iter().map(|tab| &tab.id).collect::<Vec<_>>());
    let new_ids: Vec<&NodeId> = panel.tabs.iter().map(|tab| &tab.id).collect();
    let tabs_touched = old_ids.as_ref() != Some(&new_ids);
    for (index, tab) in panel.tabs.iter().enumerate() {
        let tab_section = ids.section(&tab.id, "tab");
        kept.push(tab_section.clone());
        let order = index as u32 + 1;
        match &tab.stored {
            None => {
                let mut lines = vec![
                    format!("[{tab_section}]"),
                    format!("parent = {section}"),
                    format!("order = {order}"),
                ];
                lines.extend(tab.name.as_ref().map(|name| format!("name = {name}")));
                operations.push(insert(&tab_section, lines));
            }
            Some(stored) => {
                if !stored.parent.eq_ignore_ascii_case(&section) {
                    operations.push(super::diff::set(&tab_section, "parent", section.clone()));
                }
                if tabs_touched && stored.order != Some(order) {
                    operations.push(super::diff::set(&tab_section, "order", order.to_string()));
                }
                name_change(&tab_section, "name", stored, tab.name.as_ref(), operations);
            }
        }
        let old_children = old_tabs
            .and_then(|tabs| tabs.iter().find(|old| old.id == tab.id))
            .map(|old| old.children.as_slice());
        let grid = Grid {
            section: &tab_section,
            children: &tab.children,
            old_children,
            bounds: tab_grid(panel.size),
            visiting: &[],
            naming_cells: &[],
        };
        grid_operations(before, grid, ids, kept, operations);
    }
}

/// The `col` and `row` lines of a page child's cell.
fn cell_lines(place: Place<'_>) -> Vec<String> {
    place.cell.map_or_else(Vec::new, |cell| {
        vec![format!("col = {}", cell.column), format!("row = {}", cell.row)]
    })
}
