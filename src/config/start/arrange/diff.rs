//! An edited tree as store operations against the records it was built from.
//! A node with no record is inserted with every structural key (`parent`,
//! `order`, `size`, `target`), so a default that changes later never moves
//! it; a record no longer in the tree is removed; a stored field the edit
//! changed is set. Orders are renumbered 1..n only for the parents the edit
//! touched, and only where a child's order differs, so an untouched parent
//! keeps whatever its file says.

// -- Crate Imports --
use super::tree::{FolderNode, Node, NodeId, Stored, TileNode, Tree};
use crate::config::settings::StoreOperation;
use crate::config::start::record_id::IdDrawer;
use crate::config::start::size::TileSize;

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
        for (child_index, child) in page.children.iter().enumerate() {
            let place = Place {
                parent: &section,
                order: child_index as u32 + 1,
                touched,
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

/// Where a child goes: its parent's section, its order, and whether the
/// parent's children changed.
#[derive(Clone, Copy)]
struct Place<'a> {
    parent: &'a str,
    order: u32,
    touched: bool,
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
                format!("order = {}", place.order),
                format!("size = {}", folder.size.token()),
            ];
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
            order: index as u32 + 1,
            touched,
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
                format!("order = {}", place.order),
                format!("size = {}", tile.size.token()),
            ];
            if let Some(target) = &tile.target {
                lines.push(format!("target = {}", target.to_text()));
            }
            if let Some(path) = &tile.target_path {
                lines.push(format!("target_path = {path}"));
            }
            if let Some(name) = &tile.name {
                lines.push(format!("label = {name}"));
            }
            operations.push(insert(&section, lines));
        }
        Some(stored) => {
            placement_changes(&section, stored, place, tile.size, operations);
            name_change(&section, "label", stored, tile.name.as_ref(), operations);
        }
    }
}

/// Set `parent`, `order` and `size` where the record differs from the place.
fn placement_changes(
    section: &str,
    stored: &Stored,
    place: Place<'_>,
    size: TileSize,
    operations: &mut Vec<StoreOperation>,
) {
    if !stored.parent.eq_ignore_ascii_case(place.parent) {
        operations.push(set(section, "parent", place.parent.to_owned()));
    }
    if (place.touched || !stored.parent.eq_ignore_ascii_case(place.parent))
        && stored.order != Some(place.order)
    {
        operations.push(set(section, "order", place.order.to_string()));
    }
    if stored.size != size {
        operations.push(set(section, "size", size.token().to_owned()));
    }
}

/// Set or remove a name key that changed.
fn name_change(
    section: &str,
    key: &str,
    stored: &Stored,
    name: Option<&String>,
    operations: &mut Vec<StoreOperation>,
) {
    if stored.name.as_ref() == name {
        return;
    }
    operations.push(match name {
        Some(name) => set(section, key, name.clone()),
        None => StoreOperation::RemoveKey {
            section: section.to_owned(),
            key: key.to_owned(),
        },
    });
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

fn set(section: &str, key: &str, value: String) -> StoreOperation {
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
