//! The page side of the edits: a new page goes where it is asked; a pinned
//! tile lands at the first free cell of the first page from the one asked
//! with room for it, or of a new page.

// -- Crate Imports --
use super::cells::{has_room, place_free};
use super::tree::{Node, PageNode, TileNode, Tree};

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
    let first = page_index.min(tree.pages.len().saturating_sub(1));
    let footprint = tile.size.cells();
    let index = (first..tree.pages.len())
        .find(|index| has_room(&tree.pages[*index], footprint))
        .unwrap_or_else(|| add_page(tree, None));
    let page = &mut tree.pages[index];
    page.children.push(Node::Tile(tile));
    let last = page.children.len() - 1;
    // A page with room always takes it.
    let _ = place_free(tree, index, last);
    index
}
