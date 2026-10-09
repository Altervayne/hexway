//! The edits that work on more than one item: deleting a page, whose
//! `config.ini` tiles move to the first page rather than away, and making a
//! folder of the picked tiles.

// -- Crate Imports --
use super::edits::{Applied, focus_on};
use super::operations::{find, make_folder, move_into_folder};
use super::paging::cascade;
use super::places::{announce, identity, resolve, resolve_page};
use super::tree::{Node, NodeId, Tree};
use super::words::{EditLabel, EditSaid};
use super::{ArrangeRefusal, ItemAddress, PageAddress};
use crate::config::start::size::TileSize;

/// Delete a page; its `config.ini` tiles move to the first page.
pub(super) fn delete_page(
    tree: &mut Tree,
    address: &PageAddress,
) -> Result<Applied, ArrangeRefusal> {
    let index = resolve_page(tree, address)?;
    if tree.pages.len() <= 1 {
        return Err(ArrangeRefusal::LastPage);
    }
    let page = tree.pages.remove(index);
    // A launcher's tile goes to the first page rather than away: removed, it
    // would come back on its own as a tile with no record.
    let mut kept: Vec<Node> = Vec::new();
    for child in page.children {
        match child {
            Node::Tile(tile) if tile.locked => kept.push(Node::Tile(tile)),
            Node::Folder(folder) => {
                kept.extend(folder.children.into_iter().filter(|tile| tile.locked).map(
                    |mut tile| {
                        tile.size = TileSize::Medium;
                        Node::Tile(tile)
                    },
                ))
            }
            Node::Tile(_) => {}
        }
    }
    let moved = !kept.is_empty();
    tree.pages[0].children.extend(kept);
    let cascaded = if moved { cascade(tree, 0) } else { Vec::new() };
    let mut applied = Applied::labelled(EditLabel::DeletePage(index + 1));
    let said = moved.then_some(EditSaid::LaunchersMovedToFirstPage);
    applied.announcement = announce(tree, said, None, &cascaded);
    if applied.announcement.is_empty() {
        applied.announcement = vec![EditSaid::DeletedPage(index + 1)];
    }
    applied.page = Some(index.min(tree.pages.len() - 1));
    Ok(applied)
}

/// Put the picked tiles in a new folder where the first of them is.
pub(super) fn folder_from_selection(
    tree: &mut Tree,
    items: &[ItemAddress],
) -> Result<Applied, ArrangeRefusal> {
    let mut ids: Vec<NodeId> = Vec::new();
    for address in items {
        let path = resolve(tree, address)?;
        let is_page_tile = path.inner.is_none()
            && matches!(tree.pages[path.page].children[path.child], Node::Tile(_));
        if is_page_tile {
            ids.push(identity(tree, path).0);
        }
    }
    if ids.len() < 2 {
        return Err(ArrangeRefusal::NotAllowed);
    }
    let (folder, _) = make_folder(tree, &ids[0], &ids[1])?;
    for id in &ids[2..] {
        let path = find(tree, id).ok_or(ArrangeRefusal::Stale)?;
        move_into_folder(tree, path, &folder, None)?;
    }
    let mut applied = Applied::labelled(EditLabel::FolderFromTiles(ids.len()));
    applied.announcement = vec![EditSaid::MadeFolderFromTiles(ids.len())];
    focus_on(tree, &folder, &mut applied);
    applied.made_folder = applied.focus.clone();
    Ok(applied)
}
