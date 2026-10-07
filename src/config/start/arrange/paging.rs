//! The page side of the edits: a page that overflows pushes its last tiles to
//! the start of the next page, made when needed, so pages never grow; a new
//! page goes where it is asked; a pinned tile lands on the first page from the
//! one asked with room for it.

// -- Crate Imports --
use super::operations::Cascaded;
use super::tree::{Node, PageNode, TileNode, Tree};
use crate::config::start::flow::page_fits;

/// Push each overflowing page's last shown tiles to the start of the next
/// page, made when needed, until every page from `first` on fits.
pub(super) fn cascade(tree: &mut Tree, first: usize) -> Cascaded {
    let mut moved: Cascaded = Vec::new();
    let mut index = first;
    while index < tree.pages.len() {
        let mut pushed = false;
        for _ in 0..64 {
            let page = &tree.pages[index];
            let shown: Vec<usize> = (0..page.children.len())
                .filter(|child| !page.children[*child].is_hidden())
                .collect();
            let fits = page_fits(shown.iter().map(|child| page.children[*child].size()));
            let Some(&last) = shown.last() else { break };
            if fits || shown.len() <= 1 {
                break;
            }
            let node = tree.pages[index].children.remove(last);
            if index + 1 >= tree.pages.len() {
                add_page(tree, None);
            }
            moved.retain(|(id, _)| id != node.id());
            moved.push((node.id().clone(), index + 1));
            tree.pages[index + 1].children.insert(0, node);
            pushed = true;
        }
        if !pushed && index > first {
            break;
        }
        index += 1;
    }
    moved
}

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

/// Pin a new tile at the end of `page_index`, or of the next page with room,
/// or of a new page.
pub(super) fn pin(tree: &mut Tree, tile: TileNode, page_index: usize) -> usize {
    let first = page_index.min(tree.pages.len().saturating_sub(1));
    for index in first..tree.pages.len() {
        let page = &tree.pages[index];
        let sizes = page
            .children
            .iter()
            .filter(|child| !child.is_hidden())
            .map(Node::size)
            .chain([tile.size]);
        if page_fits(sizes) {
            tree.pages[index].children.push(Node::Tile(tile));
            return index;
        }
    }
    let index = add_page(tree, None);
    tree.pages[index].children.push(Node::Tile(tile));
    index
}
