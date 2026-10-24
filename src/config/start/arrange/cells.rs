//! The edits' side of freeform grids: a child of a page or of a tab put at
//! a cell, pushing the items it covers to the nearest free cells (`grid`),
//! or at the first free cell; an item grown in place, shifted inward at the
//! grid's edge; and a grid's children kept in reading order, row by row, so
//! `order` follows the cells. A page left holding an item with no room
//! sends it to the first free cell of the next page, made when needed.

// -- Crate Imports --
use super::ArrangeRefusal;
use super::operations::Cascaded;
use super::paging::add_page;
use super::tree::{Holder, Node, PageNode, Tree};
use crate::config::start::flow::CellPlacement;
use crate::config::start::grid::{Anchor, GridBounds, at, first_free, make_room, nearest_free};

/// The shown children of a grid with their cells, but `except`.
fn grid_cells(children: &[Node], bounds: GridBounds, except: Option<usize>) -> Vec<(usize, CellPlacement)> {
    children
        .iter()
        .enumerate()
        .filter(|(index, child)| Some(*index) != except && !child.is_hidden())
        .filter_map(|(index, child)| Some((index, child.cell()?)))
        .filter(|(_, cell)| bounds.holds(*cell))
        .collect()
}

/// The cells of `grid_cells`, without their places.
fn taken_cells(children: &[Node], bounds: GridBounds, except: Option<usize>) -> Vec<CellPlacement> {
    grid_cells(children, bounds, except)
        .into_iter()
        .map(|(_, cell)| cell)
        .collect()
}

/// The cells the page of `holder` keeps for the items a screen of fewer
/// rows shows away from it (`fit_tree`), but `moving`'s own: no other item
/// lands there. A tab keeps none.
fn reserved_cells(tree: &Tree, holder: Holder, moving: Option<usize>) -> Vec<CellPlacement> {
    let Some(page) = tree.pages.get(holder.page).filter(|_| holder.tab.is_none()) else {
        return Vec::new();
    };
    let moving = moving.and_then(|child| page.children.get(child)).map(Node::id);
    tree.reserved
        .iter()
        .filter(|(item, home, _)| *home == page.id && Some(item) != moving)
        .map(|(_, _, cell)| *cell)
        .collect()
}

/// Put the child at `child` of `holder` at `wanted`, kept on the grid,
/// pushing the items it covers, or swapping them into `vacated`, the place
/// it left on this grid; refused when neither finds room. Only a tab panel
/// moves a tab panel: a place that would move one for anything else has no
/// room. Returns the child's index once the grid is back in reading order.
pub(super) fn place_at(
    tree: &mut Tree,
    holder: Holder,
    child: usize,
    wanted: Anchor,
    vacated: Option<CellPlacement>,
) -> Result<usize, ArrangeRefusal> {
    let reserved = reserved_cells(tree, holder, Some(child));
    let (children, bounds) = tree.children_mut(holder).ok_or(ArrangeRefusal::Stale)?;
    let footprint = children[child].footprint().cells();
    let dropped = at(bounds.kept_inside(wanted, footprint), footprint);
    let others = grid_cells(children, bounds, Some(child));
    let mut cells: Vec<CellPlacement> = others.iter().map(|(_, cell)| *cell).collect();
    cells.extend(&reserved);
    let vacated = vacated.filter(|cell| bounds.holds(*cell));
    let pushed = make_room(bounds, &cells, dropped, vacated).ok_or(ArrangeRefusal::NoRoom)?;
    // A reserved cell never moves: a place that would move one has no room.
    let (pushed, kept) = pushed.split_at(others.len());
    if kept != reserved.as_slice() {
        return Err(ArrangeRefusal::NoRoom);
    }
    let panel = |index: usize| matches!(children[index], Node::Panel(_));
    let moves_panel = others.iter().zip(pushed).any(|((index, cell), moved)| cell != moved && panel(*index));
    if moves_panel && !panel(child) {
        return Err(ArrangeRefusal::NoRoom);
    }
    for ((index, _), cell) in others.into_iter().zip(pushed) {
        children[index].set_cell(Some(*cell));
    }
    children[child].set_cell(Some(dropped));
    Ok(in_reading_order(children, child))
}

/// Put the child at `child` of `holder` at the first free cell; refused when
/// there is none. Returns its index once the grid is in reading order.
pub(super) fn place_free(tree: &mut Tree, holder: Holder, child: usize) -> Result<usize, ArrangeRefusal> {
    let reserved = reserved_cells(tree, holder, Some(child));
    let (children, bounds) = tree.children_mut(holder).ok_or(ArrangeRefusal::Stale)?;
    let footprint = children[child].footprint().cells();
    let cells = [taken_cells(children, bounds, Some(child)), reserved].concat();
    let anchor = first_free(bounds, &cells, footprint).ok_or(ArrangeRefusal::NoRoom)?;
    children[child].set_cell(Some(at(anchor, footprint)));
    Ok(in_reading_order(children, child))
}

/// Put the child at `child` of `holder` in the free cell nearest `wanted`;
/// `None` when there is none, which leaves it for the overflow. Returns its
/// index once the grid is in reading order.
pub(super) fn place_near(tree: &mut Tree, holder: Holder, child: usize, wanted: Anchor) -> Option<usize> {
    let reserved = reserved_cells(tree, holder, Some(child));
    let (children, bounds) = tree.children_mut(holder)?;
    let footprint = children[child].footprint().cells();
    let cells = [taken_cells(children, bounds, Some(child)), reserved].concat();
    let anchor = nearest_free(bounds, &cells, footprint, wanted)?;
    children[child].set_cell(Some(at(anchor, footprint)));
    Some(in_reading_order(children, child))
}

/// Whether the page at `page` has a free cell for a footprint, outside the
/// cells it keeps for its items shown away from it.
pub(super) fn has_room(tree: &Tree, page: usize, footprint: (u32, u32)) -> bool {
    let Some(node) = tree.pages.get(page) else {
        return false;
    };
    let reserved = reserved_cells(tree, Holder::page(page), None);
    let cells = [taken_cells(&node.children, tree.page_bounds, None), reserved].concat();
    first_free(tree.page_bounds, &cells, footprint).is_some()
}

/// Sort a grid's shown children by their cells, row by row, leaving hidden
/// ones where they are; returns where `following` went.
pub(super) fn in_reading_order(children: &mut Vec<Node>, following: usize) -> usize {
    let shown: Vec<usize> = (0..children.len())
        .filter(|index| !children[*index].is_hidden())
        .collect();
    let mut sorted = shown.clone();
    sorted.sort_by_key(|index| {
        children[*index]
            .cell()
            .map_or((u32::MAX, u32::MAX), |cell| (cell.row, cell.column))
    });
    // Each shown slot takes the next shown child in sorted order.
    let mut order: Vec<usize> = (0..children.len()).collect();
    for (slot, from) in shown.iter().zip(&sorted) {
        order[*slot] = *from;
    }
    let mut taken: Vec<Option<Node>> = children.drain(..).map(Some).collect();
    *children = order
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
    let bounds = tree.page_bounds;
    let mut index = first;
    while index < tree.pages.len() {
        let mut sent = false;
        while let Some(child) = spilled(&tree.pages[index], bounds) {
            sent = true;
            let node = tree.pages[index].children.remove(child);
            if index + 1 >= tree.pages.len() {
                add_page(tree, None);
            }
            moved.retain(|(id, _)| id != node.id());
            moved.push((node.id().clone(), index + 1));
            let reserved = reserved_cells(tree, Holder::page(index + 1), None);
            let next = &mut tree.pages[index + 1];
            next.children.push(node);
            let last = next.children.len() - 1;
            let footprint = next.children[last].footprint().cells();
            let cells = [taken_cells(&next.children, bounds, Some(last)), reserved].concat();
            let cell = first_free(bounds, &cells, footprint).map(|anchor| at(anchor, footprint));
            next.children[last].set_cell(cell);
            if cell.is_some() {
                in_reading_order(&mut next.children, last);
            }
        }
        if !sent && index > first {
            break;
        }
        index += 1;
    }
    moved
}

/// The first shown child of `page` with no cell on the grid `bounds`.
fn spilled(page: &PageNode, bounds: GridBounds) -> Option<usize> {
    (0..page.children.len()).find(|child| {
        let node = &page.children[*child];
        !node.is_hidden() && node.cell().is_none_or(|cell| !bounds.holds(cell))
    })
}
