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
use super::tree::{FolderNode, Holder, Node, NodeId, Tree, holders};
use crate::config::start::footprint::Footprint;
use crate::config::start::grid::Anchor;
use crate::config::start::size::TileSize;

/// Where a node sits in the tree: its page, its index among the page's
/// children (a tab panel's, for a node in one of its tabs), its tab and its
/// index among that tab's children when it is in one, and its index among a
/// folder's children when it is in one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct NodePath {
    pub(super) page: usize,
    pub(super) child: usize,
    pub(super) tab: Option<(usize, usize)>,
    pub(super) inner: Option<usize>,
}

impl NodePath {
    /// The grid the node's item sits on, and its place among that grid's
    /// children.
    pub(super) fn holder(self) -> (Holder, usize) {
        match self.tab {
            None => (Holder::page(self.page), self.child),
            Some((tab, index)) => (
                Holder {
                    page: self.page,
                    tab: Some((self.child, tab)),
                },
                index,
            ),
        }
    }

    /// The path of the item at `index` of `holder`.
    pub(super) fn of(holder: Holder, index: usize) -> NodePath {
        match holder.tab {
            None => NodePath {
                page: holder.page,
                child: index,
                tab: None,
                inner: None,
            },
            Some((panel, tab)) => NodePath {
                page: holder.page,
                child: panel,
                tab: Some((tab, index)),
                inner: None,
            },
        }
    }
}

/// The tiles a cascade moved, with the page each landed on.
pub(super) type Cascaded = Vec<(NodeId, usize)>;

// ##########
// # Lookup #
// ##########

impl Tree {
    /// The item `path` names on its grid: the node itself, or the group it
    /// sits in.
    pub(super) fn item(&self, path: NodePath) -> Option<&Node> {
        let (holder, index) = path.holder();
        self.children(holder)?.0.get(index)
    }

    pub(super) fn item_mut(&mut self, path: NodePath) -> Option<&mut Node> {
        let (holder, index) = path.holder();
        self.children_mut(holder)?.0.get_mut(index)
    }
}

/// Where the node with `id` sits.
pub(super) fn find(tree: &Tree, id: &NodeId) -> Option<NodePath> {
    for holder in holders(tree) {
        let Some((children, _)) = tree.children(holder) else {
            continue;
        };
        for (index, child) in children.iter().enumerate() {
            let path = NodePath::of(holder, index);
            if child.id() == id {
                return Some(path);
            }
            if let Node::Folder(folder) = child {
                if let Some(inner) = folder.children.iter().position(|tile| tile.id == *id) {
                    return Some(NodePath {
                        inner: Some(inner),
                        ..path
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
    let (holder, index) = path.holder();
    let (children, _) = tree
        .children_mut(holder)
        .expect("a resolved path names a grid");
    let Some(inner) = path.inner else {
        return children.remove(index);
    };
    let Node::Folder(folder) = &mut children[index] else {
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
    let on_page = path.inner.is_none() && path.tab.is_none();
    let vacated = node.cell().filter(|_| on_page && path.page == page_index);
    if page_index >= tree.pages.len() {
        add_page(tree, None);
    }
    let page_index = page_index.min(tree.pages.len() - 1);
    let page = &mut tree.pages[page_index];
    page.children.push(node);
    let last = page.children.len() - 1;
    let holder = Holder::page(page_index);
    let placed = match cell {
        Some(cell) => place_at(tree, holder, last, cell, vacated),
        None => place_free(tree, holder, last),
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
    let is_folder = matches!(tree.item(folder_path), Some(Node::Folder(_)));
    let source_is_tile = path.inner.is_some() || matches!(tree.item(path), Some(Node::Tile(_)));
    if !is_folder || folder_path.inner.is_some() || !source_is_tile {
        return Err(ArrangeRefusal::NotAllowed);
    }
    let same_folder = path.inner.is_some() && path.holder() == folder_path.holder();
    let taken = if same_folder {
        let Some(Node::Folder(folder)) = tree.item_mut(path) else {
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
    let Some(Node::Folder(folder)) = tree.item_mut(destination) else {
        return Err(ArrangeRefusal::NotAllowed);
    };
    let visible = index.unwrap_or(usize::MAX);
    let at = tree_index(&folder.children, |tile| tile.hidden, visible);
    folder.children.insert(at, tile);
    Ok(())
}

/// Make a folder of the tile `target_id` on a grid and the tile
/// `dragged_id`, in the target's place, at `size`, or at the target's own
/// footprint.
pub(super) fn make_folder(
    tree: &mut Tree,
    target_id: &NodeId,
    dragged_id: &NodeId,
    size: Option<Footprint>,
) -> Result<NodeId, ArrangeRefusal> {
    let target = find(tree, target_id).ok_or(ArrangeRefusal::NotAllowed)?;
    let dragged = find(tree, dragged_id).ok_or(ArrangeRefusal::NotAllowed)?;
    let target_is_grid_tile = target.inner.is_none() && matches!(tree.item(target), Some(Node::Tile(_)));
    let dragged_is_tile = dragged.inner.is_some() || matches!(tree.item(dragged), Some(Node::Tile(_)));
    if target_id == dragged_id || !target_is_grid_tile || !dragged_is_tile {
        return Err(ArrangeRefusal::NotAllowed);
    }
    let Node::Tile(mut dragged_tile) = detach(tree, dragged) else {
        return Err(ArrangeRefusal::NotAllowed);
    };
    let target = find(tree, target_id).ok_or(ArrangeRefusal::NotAllowed)?;
    let Some(Node::Tile(mut target_tile)) = tree.item(target).cloned() else {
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
    if let Some(slot) = tree.item_mut(target) {
        *slot = Node::Folder(folder);
    }
    let (holder, index) = target.holder();
    // A folder grown past its target's cells takes room as a drop does.
    place_at(tree, holder, index, anchor.unwrap_or((0, 0)), None)?;
    Ok(id)
}
