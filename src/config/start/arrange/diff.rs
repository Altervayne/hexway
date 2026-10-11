//! An edited tree as store operations against the records it was built from.
//! A node with no record is inserted with every structural key (`parent`,
//! `order`, its cell, `size`, `target`), so a default that changes later never
//! moves it; a record no longer in the tree is removed; a stored field the
//! edit changed is set. Orders are renumbered 1..n, and a page's cells
//! written, only for the parents the edit touched, and only where a child's
//! value differs, so an untouched parent keeps whatever its file says; the
//! first edit to a page that only flowed writes every cell it shows.

// -- Crate Imports --
use super::diff_fields::{appearance_changes, child_orders, name_change, placement_changes};
use super::tree::{FolderNode, Node, NodeId, TileNode, Tree};
use crate::config::start::flow::CellPlacement;
use crate::config::start::grid::inside;
use crate::config::settings::StoreOperation;
use crate::config::start::record_id::IdDrawer;

/// The operations that turn `before` into `after`, and the section each node
/// with no record is written as. Those sections take ids from `ids`.
pub(super) fn diff(
    before: &Tree,
    after: &Tree,
    ids: &mut IdDrawer<'_>,
) -> (Vec<StoreOperation>, Vec<(NodeId, String)>) {
    let ids = &mut Sections {
        ids,
        drawn: Vec::new(),
    };
    let mut operations = Vec::new();
    let mut kept: Vec<String> = Vec::new();
    let old_pages: Vec<&NodeId> = before.pages.iter().map(|page| &page.id).collect();
    let new_pages: Vec<&NodeId> = after.pages.iter().map(|page| &page.id).collect();
    let pages_touched = old_pages != new_pages;

    for (page_index, page) in after.pages.iter().enumerate() {
        let section = ids.section(&page.id, "page");
        kept.push(section.clone());
        let order = page_index as u32 + 1;
        match &page.stored {
            None => {
                let mut lines = vec![format!("[{section}]"), format!("order = {order}")];
                if let Some(name) = &page.name {
                    lines.push(format!("name = {name}"));
                }
                operations.push(insert(&section, lines));
            }
            Some(stored) => {
                if pages_touched && stored.order != Some(order) {
                    operations.push(set(&section, "order", order.to_string()));
                }
                name_change(
                    &section,
                    "name",
                    stored,
                    page.name.as_ref(),
                    &mut operations,
                );
            }
        }
        let old_children = before
            .pages
            .iter()
            .find(|old| old.id == page.id)
            .map(|old| old.children.iter().map(Node::id).collect::<Vec<_>>());
        let new_children: Vec<&NodeId> = page.children.iter().map(Node::id).collect();
        let touched = old_children.as_ref() != Some(&new_children);
        let old_cells = before
            .pages
            .iter()
            .flat_map(|old| &old.children)
            .map(|child| (child.id(), child.cell()));
        let cells_touched = page.children.iter().any(|child| {
            old_cells
                .clone()
                .find(|(id, _)| *id == child.id())
                .is_none_or(|(_, cell)| cell != child.cell())
        });
        // A child whose record names another parent showed here only because
        // its own page had no room: writing it here writes the whole page.
        let received = page.children.iter().any(|child| {
            child
                .stored()
                .is_some_and(|stored| !stored.parent.eq_ignore_ascii_case(&section))
        });
        let page_touched = touched || cells_touched || received;
        // Cells are written only on a page the edit touched or that already
        // names them, so a page that flows keeps flowing.
        let writes_cells = page_touched
            || page
                .children
                .iter()
                .any(|child| child.stored().is_some_and(|stored| stored.cell.is_some()));
        let orders = child_orders(&page.children, page_touched);
        for (child, order) in page.children.iter().zip(orders) {
            let place = Place {
                parent: &section,
                order,
                touched: page_touched,
                cell: child
                    .cell()
                    .filter(|cell| writes_cells && inside(*cell)),
            };
            match child {
                Node::Tile(tile) => tile_operations(tile, place, ids, &mut kept, &mut operations),
                Node::Folder(folder) => {
                    folder_operations(before, folder, place, ids, &mut kept, &mut operations);
                }
            }
        }
    }

    for section in records_of(before) {
        if !kept.iter().any(|kept| kept.eq_ignore_ascii_case(&section)) {
            operations.push(StoreOperation::RemoveRecord { section });
        }
    }
    (operations, std::mem::take(&mut ids.drawn))
}

/// Where a child goes: its parent's section, its order (none to write for
/// one that must keep sorting after records with no order), whether the
/// parent's children or their cells changed, and the cell it sits at on a
/// page, to write.
#[derive(Clone, Copy)]
pub(super) struct Place<'a> {
    pub(super) parent: &'a str,
    pub(super) order: Option<u32>,
    pub(super) touched: bool,
    pub(super) cell: Option<CellPlacement>,
}

fn folder_operations(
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
            lines.push(format!("size = {}", folder.size.token()));
            if let Some(name) = &folder.name {
                lines.push(format!("name = {name}"));
            }
            operations.push(insert(&section, lines));
        }
        Some(stored) => {
            placement_changes(&section, stored, place, folder.size, operations);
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

fn tile_operations(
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
            placement_changes(&section, stored, place, tile.size, operations);
            name_change(&section, "label", stored, tile.name.as_ref(), operations);
            appearance_changes(&section, stored, tile, operations);
        }
    }
}

/// The `col` and `row` lines of a page child's cell.
fn cell_lines(place: Place<'_>) -> Vec<String> {
    place.cell.map_or_else(Vec::new, |cell| {
        vec![format!("col = {}", cell.column), format!("row = {}", cell.row)]
    })
}

/// The sections new nodes are written as, drawn as they are first needed.
struct Sections<'a, 'b> {
    ids: &'a mut IdDrawer<'b>,
    drawn: Vec<(NodeId, String)>,
}

impl Sections<'_, '_> {
    /// The section of a node: its record's, or a new one of `class`.
    fn section(&mut self, id: &NodeId, class: &str) -> String {
        match id {
            NodeId::Record(section) => section.clone(),
            NodeId::Fresh(_) => {
                let section = format!("{class}.{}", self.ids.draw());
                self.drawn.push((id.clone(), section.clone()));
                section
            }
        }
    }
}

/// Every record a tree holds, hidden tiles included.
fn records_of(tree: &Tree) -> Vec<String> {
    let mut records = Vec::new();
    let mut add = |id: &NodeId| {
        if let NodeId::Record(section) = id {
            records.push(section.clone());
        }
    };
    for page in &tree.pages {
        add(&page.id);
        for child in &page.children {
            add(child.id());
            if let Node::Folder(folder) = child {
                folder.children.iter().for_each(|tile| add(&tile.id));
            }
        }
    }
    records
}

pub(super) fn set(section: &str, key: &str, value: String) -> StoreOperation {
    StoreOperation::SetKey {
        section: section.to_owned(),
        key: key.to_owned(),
        value,
    }
}

fn insert(section: &str, lines: Vec<String>) -> StoreOperation {
    StoreOperation::InsertRecord {
        section: section.to_owned(),
        lines,
        after: None,
    }
}
