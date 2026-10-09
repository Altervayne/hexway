//! The edits as operations on the tree: move, move into a folder, make a
//! folder, remove, resize, rename, and the page edits. A tile taken out of a
//! folder leaves a folder of one as that tile and an empty folder as nothing;
//! a tile entering or leaving a folder becomes medium; a folder's target is
//! found before anything is taken out, so a folder can never dissolve under
//! its own incoming tile. A page that overflows pushes its last tiles to the
//! start of the next page, made when needed: pages never grow.

// -- Crate Imports --
use super::ArrangeRefusal;
use super::paging::{add_page, cascade};
use super::tree::{FolderNode, Node, NodeId, PageNode, Tree};
use crate::config::start::default_name::ItemName;
use crate::config::start::size::TileSize;

/// Where a node sits in the tree: its page, its index among the page's
/// children, and its index among a folder's children when it is in one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct NodePath {
    pub(super) page: usize,
    pub(super) child: usize,
    pub(super) inner: Option<usize>,
}

/// A folder a tile left dissolved: its name, and the name of the one tile it
/// became, or none when it was left empty.
pub(super) type Dissolved = Option<(ItemName, Option<ItemName>)>;

/// A node taken out of the tree, and the folder it dissolved, if any.
pub(super) struct Taken {
    pub(super) node: Node,
    pub(super) dissolved: Dissolved,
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

fn insert_shown(page: &mut PageNode, visible: usize, node: Node) {
    let index = tree_index(&page.children, Node::is_hidden, visible);
    page.children.insert(index, node);
}

// ##########
// # Detach #
// ##########

/// Take the node at `path` out of the tree.
pub(super) fn detach(tree: &mut Tree, path: NodePath) -> Taken {
    let page = &mut tree.pages[path.page];
    let Some(inner) = path.inner else {
        return Taken {
            node: page.children.remove(path.child),
            dissolved: None,
        };
    };
    let Node::Folder(folder) = &mut page.children[path.child] else {
        unreachable!("an inner path points into a folder");
    };
    let tile = folder.children.remove(inner);
    let name = super::places::folder_name(folder.name.as_deref());
    let dissolved = match folder.children.len() {
        0 => {
            page.children.remove(path.child);
            Some((name, None))
        }
        1 if !folder.children[0].hidden => {
            let mut last = folder.children.remove(0);
            last.size = TileSize::Medium;
            let into = ItemName::of(&last.shown_name, last.default_name.as_ref());
            page.children[path.child] = Node::Tile(last);
            Some((name, Some(into)))
        }
        _ => None,
    };
    Taken {
        node: Node::Tile(tile),
        dissolved,
    }
}

// ##############
// # Operations #
// ##############

/// Move the node at `path` to the `visible`-th place of `page_index`, a page
/// past the last one being made for it.
pub(super) fn move_to_page(
    tree: &mut Tree,
    path: NodePath,
    page_index: usize,
    visible: usize,
) -> (Dissolved, Cascaded) {
    let Taken {
        mut node,
        dissolved,
    } = detach(tree, path);
    if path.inner.is_some() {
        if let Node::Tile(tile) = &mut node {
            tile.size = TileSize::Medium;
        }
    }
    if page_index >= tree.pages.len() {
        add_page(tree, None);
    }
    let page_index = page_index.min(tree.pages.len() - 1);
    insert_shown(&mut tree.pages[page_index], visible, node);
    (dissolved, cascade(tree, page_index))
}

/// Move the tile at `path` into the folder `folder_id`, at `index` among its
/// shown tiles or at its end.
pub(super) fn move_into_folder(
    tree: &mut Tree,
    path: NodePath,
    folder_id: &NodeId,
    index: Option<usize>,
) -> Result<Taken, ArrangeRefusal> {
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
        Taken {
            node: Node::Tile(folder.children.remove(path.inner.unwrap_or(0))),
            dissolved: None,
        }
    } else {
        detach(tree, path)
    };
    let Node::Tile(mut tile) = taken.node else {
        return Err(ArrangeRefusal::NotAllowed);
    };
    tile.size = TileSize::Medium;
    let destination = find(tree, folder_id).ok_or(ArrangeRefusal::NotAllowed)?;
    let Node::Folder(folder) = &mut tree.pages[destination.page].children[destination.child] else {
        return Err(ArrangeRefusal::NotAllowed);
    };
    let visible = index.unwrap_or(usize::MAX);
    let at = tree_index(&folder.children, |tile| tile.hidden, visible);
    folder.children.insert(at, tile.clone());
    Ok(Taken {
        node: Node::Tile(tile),
        dissolved: taken.dissolved,
    })
}

/// Make a folder of the page tile `target_id` and the tile `dragged_id`, in
/// the target's place. The folder keeps a wide or large target's size.
pub(super) fn make_folder(
    tree: &mut Tree,
    target_id: &NodeId,
    dragged_id: &NodeId,
) -> Result<(NodeId, Dissolved), ArrangeRefusal> {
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
    let taken = detach(tree, dragged);
    let Node::Tile(mut dragged_tile) = taken.node else {
        return Err(ArrangeRefusal::NotAllowed);
    };
    let target = find(tree, target_id).ok_or(ArrangeRefusal::NotAllowed)?;
    let page = &mut tree.pages[target.page];
    let Node::Tile(mut target_tile) = page.children[target.child].clone() else {
        return Err(ArrangeRefusal::NotAllowed);
    };
    let size = match target_tile.size {
        TileSize::Large => TileSize::Large,
        TileSize::Wide => TileSize::Wide,
        _ => TileSize::Medium,
    };
    target_tile.size = TileSize::Medium;
    dragged_tile.size = TileSize::Medium;
    let id = tree.fresh();
    let folder = FolderNode {
        id: id.clone(),
        stored: None,
        size,
        name: None,
        children: vec![target_tile, dragged_tile],
    };
    tree.pages[target.page].children[target.child] = Node::Folder(folder);
    Ok((id, taken.dissolved))
}
