//! An edited tree as store operations against the records it was built from.
//! A node with no record is inserted with every structural key (`parent`,
//! `order`, its cell, `size`, `target`), so a default that changes later never
//! moves it; a record no longer in the tree is removed; a stored field the
//! edit changed is set. Orders are renumbered 1..n, and a page's cells
//! written, only for the parents the edit touched, and only where a child's
//! value differs, so an untouched parent keeps whatever its file says; the
//! first edit to a page that only flowed writes every cell it shows.

// -- Crate Imports --
use super::diff_fields::{child_orders, name_change};
use super::diff_items::{folder_operations, label_operations, tile_operations};
use super::tree::{Node, NodeId, Tree};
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
                Node::Label(label) => label_operations(label, place, ids, &mut kept, &mut operations),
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

/// The sections new nodes are written as, drawn as they are first needed.
pub(super) struct Sections<'a, 'b> {
    ids: &'a mut IdDrawer<'b>,
    drawn: Vec<(NodeId, String)>,
}

impl Sections<'_, '_> {
    /// The section of a node: its record's, or a new one of `class`.
    pub(super) fn section(&mut self, id: &NodeId, class: &str) -> String {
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

pub(super) fn insert(section: &str, lines: Vec<String>) -> StoreOperation {
    StoreOperation::InsertRecord {
        section: section.to_owned(),
        lines,
        after: None,
    }
}
