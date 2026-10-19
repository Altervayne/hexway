//! The edits as operations on the tree: put at a cell, move into a folder,
//! make a folder, remove, resize, rename, and the page edits. A folder (a
//! group) never comes apart by itself: one left holding a single tile, or
//! none, stays as it is, its size and name kept. A group made by a drop takes
//! the footprint of the tile dropped on. A tile entering or leaving a folder
//! becomes medium. A tile taken off a page leaves its cells free: gaps
//! stay.

// -- Crate Imports --
use super::ArrangeRefusal;
use super::cells::{place_at, place_free};
use super::paging::add_page;
use super::tree::{FolderNode, Node, NodeId, Tree};
use crate::config::start::footprint::Footprint;
use crate::config::start::grid::Anchor;
use crate::config::start::size::TileSize;

/// Where a node sits in the tree: its page, its index among the page's
/// children, and its index among a folder's children when it is in one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct NodePath {
    pub(super) page: usize,
    pub(super) child: usize,
    pub(super) inner: Option<usize>,
}

/// The tiles a cascade moved, with the page each landed on.
pub(super) type Cascaded = Vec<(NodeId, usize)>;

// ##########
// # Lookup #
// ##########

/// Where the node with `id` sits.
pub(super) fn find(tree: &Tree, id: &NodeId) -> Option<NodePath> {
    for (page_index, page) in tree.pages.iter().enumerate() {
        for (child_index, child) in page.children.iter().enumerate() {
            if child.id() == id {
                return Some(NodePath {
                    page: page_index,
                    child: child_index,
                    inner: None,
                });
            }
            if let Node::Folder(folder) = child {
                if let Some(inner) = folder.children.iter().position(|tile| tile.id == *id) {
                    return Some(NodePath {
                        page: page_index,
                        child: child_index,
                        inner: Some(inner),
                    });
                }
            }
        }
    }
    None
}

/// The tree index of the `visible`-th shown child of `children`, or their
/// count when `visible` is past the last shown one.
pub(super) fn tree_index<Item>(
    children: &[Item],
    hidden: impl Fn(&Item) -> bool,
    visible: usize,
) -> usize {
    children
        .iter()
        .enumerate()
        .filter(|(_, child)| !hidden(child))
        .nth(visible)
        .map_or(children.len(), |(index, _)| index)
}

// ##########
// # Detach #
// ##########

/// Take the node at `path` out of the tree. A folder it leaves stays.
pub(super) fn detach(tree: &mut Tree, path: NodePath) -> Node {
    let page = &mut tree.pages[path.page];
    let Some(inner) = path.inner else {
        return page.children.remove(path.child);
    };
    let Node::Folder(folder) = &mut page.children[path.child] else {
        unreachable!("an inner path points into a folder");
    };
    let mut tile = folder.children.remove(inner);
    tile.cell = None;
    Node::Tile(tile)
}

// ##############
// # Operations #
// ##############

/// Put the node at `path` at `cell` of `page_index`, pushing the tiles it
/// covers, or at the first free cell; a page past the last one is made for
/// it. Refused when there is no room.
pub(super) fn place_on_page(
    tree: &mut Tree,
    path: NodePath,
    page_index: usize,
    cell: Option<Anchor>,
) -> Result<NodeId, ArrangeRefusal> {
    let mut node = detach(tree, path);
    if path.inner.is_some() {
        if let Node::Tile(tile) = &mut node {
            tile.size = TileSize::Medium;
        }
    }
    let id = node.id().clone();
    let vacated = node.cell().filter(|_| path.inner.is_none() && path.page == page_index);
    if page_index >= tree.pages.len() {
        add_page(tree, None);
    }
    let page_index = page_index.min(tree.pages.len() - 1);
    let page = &mut tree.pages[page_index];
    page.children.push(node);
    let last = page.children.len() - 1;
    let placed = match cell {
        Some(cell) => place_at(tree, page_index, last, cell, vacated),
        None => place_free(tree, page_index, last),
    };
    placed?;
    Ok(id)
}

/// Move the tile at `path` into the folder `folder_id`, at `index` among its
/// shown tiles or at its end.
pub(super) fn move_into_folder(
    tree: &mut Tree,
    path: NodePath,
    folder_id: &NodeId,
    index: Option<usize>,
) -> Result<(), ArrangeRefusal> {
    let folder_path = find(tree, folder_id).ok_or(ArrangeRefusal::NotAllowed)?;
    let is_folder = matches!(
        tree.pages[folder_path.page].children[folder_path.child],
        Node::Folder(_)
    );
    let source_is_tile =
        path.inner.is_some() || matches!(tree.pages[path.page].children[path.child], Node::Tile(_));
    if !is_folder || folder_path.inner.is_some() || !source_is_tile {
        return Err(ArrangeRefusal::NotAllowed);
    }
    let same_folder =
        path.inner.is_some() && path.page == folder_path.page && path.child == folder_path.child;
    let taken = if same_folder {
        let Node::Folder(folder) = &mut tree.pages[path.page].children[path.child] else {
            unreachable!("checked above");
        };
        Node::Tile(folder.children.remove(path.inner.unwrap_or(0)))
    } else {
        detach(tree, path)
    };
    let Node::Tile(mut tile) = taken else {
        return Err(ArrangeRefusal::NotAllowed);
    };
    tile.size = TileSize::Medium;
    tile.cell = None;
    let destination = find(tree, folder_id).ok_or(ArrangeRefusal::NotAllowed)?;
    let Node::Folder(folder) = &mut tree.pages[destination.page].children[destination.child] else {
        return Err(ArrangeRefusal::NotAllowed);
    };
    let visible = index.unwrap_or(usize::MAX);
    let at = tree_index(&folder.children, |tile| tile.hidden, visible);
    folder.children.insert(at, tile);
    Ok(())
}

/// Make a folder of the page tile `target_id` and the tile `dragged_id`, in
/// the target's place, at `size`, or at the target's own footprint.
pub(super) fn make_folder(
    tree: &mut Tree,
    target_id: &NodeId,
    dragged_id: &NodeId,
    size: Option<Footprint>,
) -> Result<NodeId, ArrangeRefusal> {
    let target = find(tree, target_id).ok_or(ArrangeRefusal::NotAllowed)?;
    let dragged = find(tree, dragged_id).ok_or(ArrangeRefusal::NotAllowed)?;
    let target_is_page_tile = target.inner.is_none()
        && matches!(
            tree.pages[target.page].children[target.child],
            Node::Tile(_)
        );
    let dragged_is_tile = dragged.inner.is_some()
        || matches!(
            tree.pages[dragged.page].children[dragged.child],
            Node::Tile(_)
        );
    if target_id == dragged_id || !target_is_page_tile || !dragged_is_tile {
        return Err(ArrangeRefusal::NotAllowed);
    }
    let Node::Tile(mut dragged_tile) = detach(tree, dragged) else {
        return Err(ArrangeRefusal::NotAllowed);
    };
    let target = find(tree, target_id).ok_or(ArrangeRefusal::NotAllowed)?;
    let page = &mut tree.pages[target.page];
    let Node::Tile(mut target_tile) = page.children[target.child].clone() else {
        return Err(ArrangeRefusal::NotAllowed);
    };
    let size = size.unwrap_or_else(|| target_tile.size.footprint());
    target_tile.size = TileSize::Medium;
    dragged_tile.size = TileSize::Medium;
    let anchor = target_tile.cell.map(|cell| (cell.column, cell.row));
    target_tile.cell = None;
    let id = tree.fresh();
    let folder = FolderNode {
        id: id.clone(),
        stored: None,
        size,
        name: None,
        children: vec![target_tile, dragged_tile],
        cell: None,
    };
    tree.pages[target.page].children[target.child] = Node::Folder(folder);
    // A folder grown past its target's cells takes room as a drop does.
    place_at(tree, target.page, target.child, anchor.unwrap_or((0, 0)), None)?;
    Ok(id)
}
