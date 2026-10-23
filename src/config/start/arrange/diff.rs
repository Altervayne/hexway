//! An edited tree as store operations against the records it was built from.
//! A node with no record is inserted with every structural key (`parent`,
//! `order`, its cell, `size`, `target`), so a default that changes later never
//! moves it; a record no longer in the tree is removed; a stored field the
//! edit changed is set. Orders are renumbered 1..n, and a grid's cells
//! written, only for the pages and tabs the edit touched, and only where a
//! child's value differs, so an untouched parent keeps whatever its file
//! says; the first edit to a grid that only flowed writes every cell it
//! shows.

// -- Crate Imports --
use super::diff_fields::{child_orders, name_change};
use super::diff_items::{folder_operations, label_operations, panel_operations, tile_operations};
use super::tree::{Node, NodeId, Tree};
use crate::config::settings::StoreOperation;
use crate::config::start::flow::CellPlacement;
use crate::config::start::grid::{GridBounds, PAGE_GRID};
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
    // The pages whose cells this edit writes, which a visitor from them
    // writes its own cell at home with: a page shows before its visitors.
    let mut naming_cells: Vec<String> = Vec::new();
    let old_pages: Vec<&NodeId> = before.pages.iter().map(|page| &page.id).collect();
    let new_pages: Vec<&NodeId> = after.pages.iter().map(|page| &page.id).collect();
    let pages_touched = old_pages != new_pages;

    for (page_index, page) in after.pages.iter().enumerate() {
        let old_children = before
            .pages
            .iter()
            .find(|old| old.id == page.id)
            .map(|old| old.children.as_slice());
        let visiting: Vec<bool> = page
            .children
            .iter()
            .map(|child| left_visiting(before, old_children, child))
            .collect();
        // A page shown only for items away from home is never written.
        let only_visitors = page.stored.is_none() && !visiting.is_empty() && visiting.iter().all(|visiting| *visiting);
        let section = match only_visitors {
            true => String::new(),
            false => ids.section(&page.id, "page"),
        };
        kept.push(section.clone());
        let order = page_index as u32 + 1;
        match &page.stored {
            None if only_visitors => {}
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
        let grid = Grid {
            section: &section,
            children: &page.children,
            old_children,
            bounds: PAGE_GRID,
            visiting: &visiting,
            naming_cells: &naming_cells,
        };
        if grid_operations(before, grid, ids, &mut kept, &mut operations) {
            naming_cells.push(section);
        }
    }

    for section in records_of(before) {
        if !kept.iter().any(|kept| kept.eq_ignore_ascii_case(&section)) {
            operations.push(StoreOperation::RemoveRecord { section });
        }
    }
    (operations, std::mem::take(&mut ids.drawn))
}

/// One grid of the edited tree: its parent's section, its children now and
/// before the edit (none for a grid the edit made), its size, which children
/// show there away from a home the edit left them (none in a tab), and the
/// pages this edit writes cells on so far.
pub(super) struct Grid<'a> {
    pub(super) section: &'a str,
    pub(super) children: &'a [Node],
    pub(super) old_children: Option<&'a [Node]>,
    pub(super) bounds: GridBounds,
    pub(super) visiting: &'a [bool],
    pub(super) naming_cells: &'a [String],
}

/// Whether `child`, now on the page whose children were `old_children`, is
/// an item the screen shows away from home that the edit left where it was:
/// its record keeps its home.
fn left_visiting(before: &Tree, old_children: Option<&[Node]>, child: &Node) -> bool {
    child.stored().is_some()
        && before.fitted.iter().any(|(id, _)| id == child.id())
        && old_children.is_some_and(|old| {
            old.iter()
                .any(|node| node.id() == child.id() && node.cell() == child.cell())
        })
}

/// The operations for a page's or a tab's children; whether its children's
/// cells are written.
pub(super) fn grid_operations(
    before: &Tree,
    grid: Grid<'_>,
    ids: &mut Sections<'_, '_>,
    kept: &mut Vec<String>,
    operations: &mut Vec<StoreOperation>,
) -> bool {
    let old_ids = grid
        .old_children
        .map(|children| children.iter().map(Node::id).collect::<Vec<_>>());
    let new_ids: Vec<&NodeId> = grid.children.iter().map(Node::id).collect();
    let touched = old_ids.as_ref() != Some(&new_ids);
    let old_cells = |id: &NodeId| old_nodes(before).find(|node| node.id() == id).map(Node::cell);
    let cells_touched = grid
        .children
        .iter()
        .any(|child| old_cells(child.id()).is_none_or(|cell| cell != child.cell()));
    let visiting = |index: usize| grid.visiting.get(index).copied().unwrap_or(false);
    // A child whose record names another parent showed here only because
    // its own grid had no room: writing it here writes the whole grid. A
    // child shown here away from home keeps its own.
    let received = grid.children.iter().enumerate().any(|(index, child)| {
        !visiting(index)
            && child
                .stored()
                .is_some_and(|stored| !stored.parent.eq_ignore_ascii_case(grid.section))
    });
    let grid_touched = touched || cells_touched || received;
    // Cells are written only on a grid the edit touched or that already
    // names them, so a grid that flows keeps flowing.
    let writes_cells = grid_touched
        || grid.children.iter().enumerate().any(|(index, child)| {
            !visiting(index) && child.stored().is_some_and(|stored| stored.cell.is_some())
        });
    let orders = child_orders(grid.children, grid_touched);
    for (index, (child, order)) in grid.children.iter().zip(orders).enumerate() {
        let place = match child.stored().filter(|_| visiting(index)) {
            // Written as stored: its home, its order, its cell there; once
            // its home names cells, the cell it holds there too.
            Some(stored) => {
                let named = grid.naming_cells.iter().any(|home| home.eq_ignore_ascii_case(&stored.parent));
                let home = before.fitted.iter().find(|(id, _)| id == child.id()).map(|(_, cell)| *cell);
                Place {
                    parent: &stored.parent,
                    order: stored.order,
                    touched: named,
                    cell: home.filter(|_| named),
                }
            }
            None => Place {
                parent: grid.section,
                order,
                touched: grid_touched,
                cell: child
                    .cell()
                    .filter(|cell| writes_cells && grid.bounds.holds(*cell)),
            },
        };
        match child {
            Node::Tile(tile) => tile_operations(tile, place, ids, kept, operations),
            Node::Folder(folder) => folder_operations(before, folder, place, ids, kept, operations),
            Node::Label(label) => label_operations(label, place, ids, kept, operations),
            Node::Panel(panel) => panel_operations(before, panel, place, ids, kept, operations),
        }
    }
    writes_cells
}

/// Every node of a tree on a grid: each page's children, then each of their
/// tabs' children.
pub(super) fn old_nodes(tree: &Tree) -> impl Iterator<Item = &Node> + Clone {
    let on_pages = tree.pages.iter().flat_map(|page| page.children.iter());
    on_pages.clone().chain(
        on_pages
            .flat_map(|node| node.tabs().iter())
            .flat_map(|tab| tab.children.iter()),
    )
}

/// Where a child goes: its parent's section, its order (none to write for
/// one that must keep sorting after records with no order), whether the
/// parent's children or their cells changed, and the cell it sits at on a
/// page or a tab, to write.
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

/// Every record a tree holds, hidden tiles and every tab included.
fn records_of(tree: &Tree) -> Vec<String> {
    let mut records = Vec::new();
    let mut add = |id: &NodeId| {
        if let NodeId::Record(section) = id {
            records.push(section.clone());
        }
    };
    let add_node = |node: &Node, add: &mut dyn FnMut(&NodeId)| {
        add(node.id());
        if let Node::Folder(folder) = node {
            folder.children.iter().for_each(|tile| add(&tile.id));
        }
    };
    for page in &tree.pages {
        add(&page.id);
        for child in &page.children {
            add_node(child, &mut add);
            for tab in child.tabs() {
                add(&tab.id);
                tab.children.iter().for_each(|node| add_node(node, &mut add));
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
