//! Sending the tree's children to the pages they show on: first as the
//! stored grid resolves them (`place_pages`), a child with no room on its
//! page on the page it shows on; then for a screen of fewer rows
//! (`fit_tree`), a child in a row the screen lacks on the page it visits,
//! kept in `fitted` with its cell at home, so the diff writes it only once
//! an edit moves it, or writes that cell when its home starts naming cells;
//! the rows of that home the screen shows stay reserved for it.
//! Either way a page's own children stay first, in order, arrivals after
//! them, and hidden children stay where they are, so the tree agrees with
//! the layout Start shows.

// -- Crate Imports --
use super::super::flow::CellPlacement;
use super::super::grid::Wanted;
use super::super::grid_pages::{LayoutCells, distribute, resolve_pages};
use super::super::occupancy::shown_grid;
use super::super::screen_fit::{cut_to_rows, fit_to_rows};
use super::tree::{Node, NodeId, PageNode, Tree};

/// Give every shown child the cell it shows at, as the layout resolves it:
/// a child with no room on its page moves to the page it shows on, after
/// that page's own children, and the pages past the last that show such
/// children are added, unwritten. Hidden children stay where they are.
pub(super) fn place_pages(tree: &mut Tree) {
    let wanted: Vec<Vec<Wanted>> = tree
        .pages
        .iter()
        .map(|page| {
            shown_children(page)
                .map(|child| Wanted {
                    footprint: child.footprint(),
                    // A child a tab had no room for names a cell of the tab,
                    // none of the page.
                    cell: child
                        .stored()
                        .filter(|stored| !stored.parent.starts_with("tab."))
                        .and_then(|stored| stored.cell),
                    yields: matches!(child, Node::Tile(tile) if tile.locked),
                })
                .collect()
        })
        .collect();
    let cells = resolve_pages(&wanted);
    send_children(tree, &cells, |cell| cell);
}

/// Place the tree as a screen of `rows` rows shows it: each child in a row
/// the screen lacks visits the page it shows on and is kept in `fitted`,
/// every cell is cut to the shown rows, and edits place within them.
pub(in crate::config::start) fn fit_tree(tree: &mut Tree, rows: u32) {
    let bounds = shown_grid(rows);
    tree.page_bounds = bounds;
    let cells: Vec<Vec<CellPlacement>> = tree
        .pages
        .iter()
        .map(|page| shown_children(page).filter_map(Node::cell).collect())
        .collect();
    // A child with no cell cannot be placed for the screen: leave the tree
    // as the stored grid has it.
    let complete = tree
        .pages
        .iter()
        .zip(&cells)
        .all(|(page, cells)| shown_children(page).count() == cells.len());
    if !complete {
        return;
    }
    let fit = fit_to_rows(&cells, bounds.rows);
    let visitors: Vec<(NodeId, NodeId, CellPlacement)> = tree
        .pages
        .iter()
        .zip(&fit.visiting)
        .zip(&cells)
        .flat_map(|((page, visiting), cells)| {
            shown_children(page)
                .zip(visiting)
                .zip(cells)
                .filter(|((_, visiting), _)| **visiting)
                .map(|((child, _), cell)| (child.id().clone(), page.id.clone(), *cell))
        })
        .collect();
    // A visitor whose home starts in a row the screen shows keeps those
    // cells at home, so nothing placed now takes them from it.
    tree.reserved = visitors
        .iter()
        .filter(|(_, _, cell)| cell.row < bounds.rows)
        .map(|(child, page, cell)| (child.clone(), page.clone(), cut_to_rows(*cell, bounds.rows)))
        .collect();
    tree.fitted = visitors.into_iter().map(|(child, _, cell)| (child, cell)).collect();
    send_children(tree, &fit.cells, |cell| cut_to_rows(cell, bounds.rows));
}

/// A page's children that show: every one but the hidden tiles.
fn shown_children(page: &PageNode) -> impl Iterator<Item = &Node> {
    page.children.iter().filter(|child| !child.is_hidden())
}

/// Move each shown child to the page `cells` sends it to, at its cell as
/// `cell_of` gives it, adding the pages past the last it names.
fn send_children(tree: &mut Tree, cells: &LayoutCells, cell_of: impl Fn(CellPlacement) -> CellPlacement) {
    while tree.pages.len() < cells.pages {
        let id = tree.fresh();
        tree.pages.push(PageNode {
            id,
            stored: None,
            name: None,
            children: Vec::new(),
        });
    }
    // Each page's children, hidden ones apart, and the shown ones by page.
    let mut kept: Vec<Vec<Option<Node>>> = Vec::with_capacity(tree.pages.len());
    let mut shown: Vec<Vec<Node>> = Vec::with_capacity(tree.pages.len());
    for page in &mut tree.pages {
        let mut page_kept = Vec::new();
        let mut page_shown = Vec::new();
        for child in page.children.drain(..) {
            if child.is_hidden() {
                page_kept.push(Some(child));
            } else {
                page_kept.push(None);
                page_shown.push(child);
            }
        }
        kept.push(page_kept);
        shown.push(page_shown);
    }
    let stays: Vec<Vec<bool>> = cells
        .placed
        .iter()
        .enumerate()
        .map(|(page, placed)| placed.iter().map(|(to, _)| *to == page).collect())
        .chain(std::iter::repeat_with(Vec::new))
        .take(tree.pages.len())
        .collect();
    let mut placed = distribute(shown, cells).into_iter();
    for ((page, page_kept), stays) in tree.pages.iter_mut().zip(kept).zip(stays) {
        let mut arriving = placed.next().unwrap_or_default().into_iter();
        let mut own = stays.into_iter();
        for slot in page_kept {
            match slot {
                Some(hidden) => page.children.push(hidden),
                None if own.next() == Some(true) => {
                    if let Some((mut node, cell)) = arriving.next() {
                        node.set_cell(Some(cell_of(cell)));
                        page.children.push(node);
                    }
                }
                None => {}
            }
        }
        for (mut node, cell) in arriving {
            node.set_cell(Some(cell_of(cell)));
            page.children.push(node);
        }
    }
}
