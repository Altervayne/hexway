//! One item of an edited tree as store operations: a node with no record
//! inserted with every structural key, a kept record changed only where it
//! differs. A folder writes its tiles under it, in order; a group's size is
//! written as a token whenever one has its footprint, a label's always as
//! columns by rows.

// -- Crate Imports --
use super::diff::{Place, Sections, insert};
use super::diff_fields::{align_change, appearance_changes, name_change, placement_changes};
use super::tree::{FolderNode, LabelNode, Node, NodeId, TileNode, Tree};
use crate::config::settings::StoreOperation;
use crate::config::start::footprint::{GROUP_FOOTPRINTS, LABEL_FOOTPRINTS};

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
    let old_children: Option<Vec<&NodeId>> = before
        .pages
        .iter()
        .flat_map(|page| &page.children)
        .find_map(|child| match child {
            Node::Folder(old) if old.id == folder.id => {
                Some(old.children.iter().map(|tile| &tile.id).collect())
            }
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

/// The `col` and `row` lines of a page child's cell.
fn cell_lines(place: Place<'_>) -> Vec<String> {
    place.cell.map_or_else(Vec::new, |cell| {
        vec![format!("col = {}", cell.column), format!("row = {}", cell.row)]
    })
}
