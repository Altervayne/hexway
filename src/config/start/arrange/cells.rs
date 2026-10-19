//! The edits' side of freeform pages: a page's tile, folder or label put at a cell,
//! pushing the tiles it covers to the nearest free cells (`grid`), or at the
//! first free cell; a tile grown in place, shifted inward at the grid's edge;
//! and a page's children kept in reading order, row by row, so `order`
//! follows the cells. A page left holding a tile with no room sends it to
//! the first free cell of the next page, made when needed.

// -- Crate Imports --
use super::ArrangeRefusal;
use super::operations::Cascaded;
use super::paging::add_page;
use super::tree::{Node, PageNode, Tree};
use crate::config::start::flow::CellPlacement;
use crate::config::start::grid::{Anchor, at, first_free, inside, kept_inside, make_room, nearest_free};

/// The shown children of `page` with their cells, but `except`.
fn page_cells(page: &PageNode, except: Option<usize>) -> Vec<(usize, CellPlacement)> {
    page.children
        .iter()
        .enumerate()
        .filter(|(index, child)| Some(*index) != except && !child.is_hidden())
        .filter_map(|(index, child)| Some((index, child.cell()?)))
        .filter(|(_, cell)| inside(*cell))
        .collect()
}

/// Put the child at `child` of `page` at `wanted`, kept on the grid, pushing
/// the tiles it covers, or swapping them into `vacated`, the place it left on
/// this page; refused when neither finds room. Returns the child's index once
/// the page is back in reading order.
pub(super) fn place_at(
    tree: &mut Tree,
    page: usize,
    child: usize,
    wanted: Anchor,
    vacated: Option<CellPlacement>,
) -> Result<usize, ArrangeRefusal> {
    let node = &tree.pages[page].children[child];
    let footprint = node.footprint().cells();
    let dropped = at(kept_inside(wanted, footprint), footprint);
    let others = page_cells(&tree.pages[page], Some(child));
    let cells: Vec<CellPlacement> = others.iter().map(|(_, cell)| *cell).collect();
    let vacated = vacated.filter(|cell| inside(*cell));
    let pushed = make_room(&cells, dropped, vacated).ok_or(ArrangeRefusal::NoRoom)?;
    let children = &mut tree.pages[page].children;
    for ((index, _), cell) in others.into_iter().zip(pushed) {
        children[index].set_cell(Some(cell));
    }
    children[child].set_cell(Some(dropped));
    Ok(in_reading_order(&mut tree.pages[page], child))
}

/// Put the child at `child` of `page` at the first free cell; refused when
/// there is none. Returns its index once the page is in reading order.
pub(super) fn place_free(
    tree: &mut Tree,
    page: usize,
    child: usize,
) -> Result<usize, ArrangeRefusal> {
    let footprint = tree.pages[page].children[child].footprint().cells();
    let cells: Vec<CellPlacement> = page_cells(&tree.pages[page], Some(child))
        .into_iter()
        .map(|(_, cell)| cell)
        .collect();
    let anchor = first_free(&cells, footprint).ok_or(ArrangeRefusal::NoRoom)?;
    tree.pages[page].children[child].set_cell(Some(at(anchor, footprint)));
    Ok(in_reading_order(&mut tree.pages[page], child))
}

/// Put the child at `child` of `page` in the free cell nearest `wanted`;
/// `None` when there is none, which leaves it for the overflow. Returns its
/// index once the page is in reading order.
pub(super) fn place_near(tree: &mut Tree, page: usize, child: usize, wanted: Anchor) -> Option<usize> {
    let footprint = tree.pages[page].children[child].footprint().cells();
    let cells: Vec<CellPlacement> = page_cells(&tree.pages[page], Some(child))
        .into_iter()
        .map(|(_, cell)| cell)
        .collect();
    let anchor = nearest_free(&cells, footprint, wanted)?;
    tree.pages[page].children[child].set_cell(Some(at(anchor, footprint)));
    Some(in_reading_order(&mut tree.pages[page], child))
}

/// Whether `page` has a free cell for a footprint.
pub(super) fn has_room(page: &PageNode, footprint: (u32, u32)) -> bool {
    let cells: Vec<CellPlacement> = page_cells(page, None)
        .into_iter()
        .map(|(_, cell)| cell)
        .collect();
    first_free(&cells, footprint).is_some()
}

/// Sort `page`'s shown children by their cells, row by row, leaving hidden
/// ones where they are; returns where `following` went.
pub(super) fn in_reading_order(page: &mut PageNode, following: usize) -> usize {
    let shown: Vec<usize> = (0..page.children.len())
        .filter(|index| !page.children[*index].is_hidden())
        .collect();
    let mut sorted = shown.clone();
    sorted.sort_by_key(|index| {
        page.children[*index]
            .cell()
            .map_or((u32::MAX, u32::MAX), |cell| (cell.row, cell.column))
    });
    // Each shown slot takes the next shown child in sorted order.
    let mut order: Vec<usize> = (0..page.children.len()).collect();
    for (slot, from) in shown.iter().zip(&sorted) {
        order[*slot] = *from;
    }
    let mut taken: Vec<Option<Node>> = page.children.drain(..).map(Some).collect();
    page.children = order
        .iter()
        .filter_map(|from| taken[*from].take())
        .collect();
    order
        .iter()
        .position(|from| *from == following)
        .unwrap_or(following)
}

/// Send each shown child with no cell on the grid, from page `first` on, to
/// the first free cell of the next page, made when needed; a page after
/// `first` that sends nothing on ends it.
pub(super) fn settle_overflow(tree: &mut Tree, first: usize) -> Cascaded {
    let mut moved: Cascaded = Vec::new();
    let mut index = first;
    while index < tree.pages.len() {
        let mut sent = false;
        while let Some(child) = spilled(&tree.pages[index]) {
            sent = true;
            let node = tree.pages[index].children.remove(child);
            if index + 1 >= tree.pages.len() {
                add_page(tree, None);
            }
            moved.retain(|(id, _)| id != node.id());
            moved.push((node.id().clone(), index + 1));
            let next = &mut tree.pages[index + 1];
            next.children.push(node);
            let last = next.children.len() - 1;
            let footprint = next.children[last].footprint().cells();
            let cells: Vec<CellPlacement> = page_cells(next, Some(last))
                .into_iter()
                .map(|(_, cell)| cell)
                .collect();
            let cell = first_free(&cells, footprint).map(|anchor| at(anchor, footprint));
            next.children[last].set_cell(cell);
            if cell.is_some() {
                in_reading_order(next, last);
            }
        }
        if !sent && index > first {
            break;
        }
        index += 1;
    }
    moved
}

/// The first shown child of `page` with no cell on the grid.
fn spilled(page: &PageNode) -> Option<usize> {
    (0..page.children.len()).find(|child| {
        let node = &page.children[*child];
        !node.is_hidden() && node.cell().is_none_or(|cell| !inside(cell))
    })
}
