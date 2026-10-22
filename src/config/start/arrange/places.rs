//! Where an edit's places are in the tree: an address Start showed checked
//! against the record expected there, the address a node shows at now, what a
//! node is called, and the footer line a step announces.

// -- Crate Imports --
use super::operations::{NodePath, find, tree_index};
use super::tree::{Holder, Node, NodeId, TileNode, Tree};
use super::words::EditSaid;
use super::{ArrangeRefusal, ItemAddress, PageAddress, TabSpot};
use crate::config::start::default_name::{DefaultName, ItemName};
use crate::config::start::target::TileTarget;

// ##########
// # Places #
// ##########

/// The tree path of what `address` names, checked against the record
/// expected there.
pub(super) fn resolve(tree: &Tree, address: &ItemAddress) -> Result<NodePath, ArrangeRefusal> {
    let page = tree.pages.get(address.page).ok_or(ArrangeRefusal::Stale)?;
    let child = tree_index(&page.children, Node::is_hidden, address.index);
    let path = match address.tab {
        None => NodePath::of(Holder::page(address.page), child),
        Some(spot) => {
            let holder = Holder {
                page: address.page,
                tab: Some((child, spot.tab)),
            };
            let (children, _) = tree.children(holder).ok_or(ArrangeRefusal::Stale)?;
            NodePath::of(holder, tree_index(children, Node::is_hidden, spot.index))
        }
    };
    let node = tree.item(path).ok_or(ArrangeRefusal::Stale)?;
    let (id, inner) = match (node, address.folder_index) {
        (_, None) => (node.id(), None),
        (Node::Folder(folder), Some(visible)) => {
            let inner = tree_index(&folder.children, |tile| tile.hidden, visible);
            let tile = folder.children.get(inner).ok_or(ArrangeRefusal::Stale)?;
            (&tile.id, Some(inner))
        }
        (Node::Tile(_) | Node::Label(_) | Node::Panel(_), Some(_)) => return Err(ArrangeRefusal::Stale),
    };
    let matches = match (id, &address.record) {
        (NodeId::Record(record), Some(expected)) => record.eq_ignore_ascii_case(expected),
        (NodeId::Fresh(_), None) => true,
        _ => false,
    };
    if !matches {
        return Err(ArrangeRefusal::Stale);
    }
    Ok(NodePath { inner, ..path })
}

pub(super) fn resolve_page(tree: &Tree, address: &PageAddress) -> Result<usize, ArrangeRefusal> {
    let page = tree.pages.get(address.index).ok_or(ArrangeRefusal::Stale)?;
    let matches = match (&page.id, &address.record) {
        (NodeId::Record(record), Some(expected)) => record.eq_ignore_ascii_case(expected),
        (NodeId::Fresh(_), None) => true,
        _ => false,
    };
    matches
        .then_some(address.index)
        .ok_or(ArrangeRefusal::Stale)
}

/// How many of `children` before `index` show.
fn shown_before(children: &[Node], index: usize) -> usize {
    children[..index]
        .iter()
        .filter(|child| !child.is_hidden())
        .count()
}

/// Where the node `id` shows now.
pub(super) fn address_of(tree: &Tree, id: &NodeId) -> Option<ItemAddress> {
    let path = find(tree, id)?;
    let page = &tree.pages[path.page];
    let tab = match path.tab {
        None => None,
        Some((tab, index)) => {
            let (children, _) = tree.children(path.holder().0)?;
            Some(TabSpot {
                tab,
                index: shown_before(children, index),
            })
        }
    };
    let folder_index = path.inner.and_then(|inner| match tree.item(path)? {
        Node::Folder(folder) => Some(
            folder.children[..inner]
                .iter()
                .filter(|tile| !tile.hidden)
                .count(),
        ),
        Node::Tile(_) | Node::Label(_) | Node::Panel(_) => None,
    });
    Some(ItemAddress {
        page: path.page,
        index: shown_before(&page.children, path.child),
        tab,
        folder_index,
        record: match id {
            NodeId::Record(record) => Some(record.clone()),
            NodeId::Fresh(_) => None,
        },
    })
}

/// The node at `path` and the name it shows.
pub(super) fn identity(tree: &Tree, path: NodePath) -> (NodeId, ItemName) {
    let tile_name = |tile: &TileNode| ItemName::of(&tile.shown_name, tile.default_name.as_ref());
    let Some(node) = tree.item(path) else {
        return (NodeId::Fresh(0), ItemName::Own(String::new()));
    };
    match (node, path.inner) {
        (Node::Folder(folder), Some(inner)) => {
            let tile = &folder.children[inner];
            (tile.id.clone(), tile_name(tile))
        }
        (Node::Folder(folder), None) => (folder.id.clone(), folder_name(folder.name.as_deref())),
        (Node::Tile(tile), _) => (tile.id.clone(), tile_name(tile)),
        (Node::Label(label), _) => {
            let name = label
                .text
                .clone()
                .map_or(ItemName::Default(DefaultName::Divider), ItemName::Own);
            (label.id.clone(), name)
        }
        // A panel goes by its first tab's name.
        (Node::Panel(panel), _) => {
            let name = panel.tabs.first().and_then(|tab| tab.name.clone());
            (panel.id.clone(), name.map_or(ItemName::Default(DefaultName::UnnamedTab(1)), ItemName::Own))
        }
    }
}

/// A folder's own name, or the one Hexway words for a folder with none.
pub(super) fn folder_name(name: Option<&str>) -> ItemName {
    match name {
        Some(name) => ItemName::Own(name.to_owned()),
        None => ItemName::Default(DefaultName::UnnamedFolder),
    }
}

/// Whether removing what `path` names would remove a shown launcher tile.
pub(super) fn locks(tree: &Tree, path: NodePath) -> bool {
    match (tree.item(path), path.inner) {
        (Some(Node::Folder(folder)), Some(inner)) => folder.children[inner].locked,
        (Some(Node::Folder(folder)), None) => folder
            .children
            .iter()
            .any(|tile| tile.locked && !tile.hidden),
        (Some(Node::Tile(tile)), _) => tile.locked,
        (Some(Node::Label(_) | Node::Panel(_)) | None, _) => false,
    }
}

/// The footer line for a step: what it says itself, and the tiles a cascade
/// moved.
pub(super) fn announce(tree: &Tree, said: Option<EditSaid>, cascaded: &[(NodeId, usize)]) -> Vec<EditSaid> {
    let mut parts: Vec<EditSaid> = said.into_iter().collect();
    if let Some((first, page)) = cascaded.first() {
        let name =
            find(tree, first).map_or(ItemName::Own(String::new()), |path| identity(tree, path).1);
        parts.push(EditSaid::MovedToPage {
            name,
            others: cascaded.len() - 1,
            page: page + 1,
        });
    }
    parts
}

/// Name each app tile with no label of its own as the installed app is named.
pub(super) fn name_apps(tree: &mut Tree, app_name: &dyn Fn(&str) -> Option<String>) {
    let name = |tile: &mut TileNode| {
        if let (None, Some(TileTarget::App(parsing_name))) = (&tile.name, &tile.target) {
            if let Some(found) = app_name(parsing_name) {
                tile.shown_name = found;
            }
        }
    };
    for holder in super::tree::holders(tree) {
        let Some((children, _)) = tree.children_mut(holder) else {
            continue;
        };
        for child in children.iter_mut() {
            match child {
                Node::Tile(tile) => name(tile),
                Node::Folder(folder) => folder.children.iter_mut().for_each(name),
                Node::Label(_) | Node::Panel(_) => {}
            }
        }
    }
}
