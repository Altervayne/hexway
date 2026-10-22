//! The page side of the edits: a new page goes where it is asked; a pinned
//! tile, a new group or a new label lands on the first page from the one
//! asked with room for it, or on a new page.

// -- Crate Imports --
use super::cells::{has_room, place_free, place_near};
use super::tree::{Holder, Node, PageNode, TileNode, Tree};
use crate::config::start::grid::{Anchor, PAGE_GRID};

/// Insert an empty page at `at`, or after the last page.
pub(super) fn add_page(tree: &mut Tree, at: Option<usize>) -> usize {
    let id = tree.fresh();
    let index = at.unwrap_or(tree.pages.len()).min(tree.pages.len());
    tree.pages.insert(
        index,
        PageNode {
            id,
            stored: None,
            name: None,
            children: Vec::new(),
        },
    );
    index
}

/// Pin a new tile at the first free cell of `page_index`, or of the next
/// page with room, or of a new page.
pub(super) fn pin(tree: &mut Tree, tile: TileNode, page_index: usize) -> usize {
    land(tree, Node::Tile(tile), page_index, None)
}

/// Put a new node on `page_index`: at the free place nearest `cell` when
/// one is given, else at the first free one; on the next page with room, or
/// a new page, when this one has none. Returns the page it landed on.
pub(super) fn land(tree: &mut Tree, node: Node, page_index: usize, cell: Option<Anchor>) -> usize {
    let first = page_index.min(tree.pages.len().saturating_sub(1));
    let footprint = node.footprint().cells();
    let index = (first..tree.pages.len())
        .find(|index| has_room(&tree.pages[*index].children, PAGE_GRID, footprint))
        .unwrap_or_else(|| add_page(tree, None));
    let page = &mut tree.pages[index];
    page.children.push(node);
    let last = page.children.len() - 1;
    let holder = Holder::page(index);
    let near = cell
        .filter(|_| index == first)
        .and_then(|cell| place_near(tree, holder, last, cell));
    if near.is_none() {
        // A page with room always takes it.
        let _ = place_free(tree, holder, last);
    }
    index
}
