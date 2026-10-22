//! The edits that work on more than one item: deleting a page, whose
//! `config.ini` tiles move to the first free cells of the first page rather
//! than away, making a folder of the picked tiles, taking a group apart, and
//! resetting the whole layout.

// -- Crate Imports --
use super::edits::{Applied, focus_on};
use super::operations::{detach, find, make_folder, move_into_folder};
use super::cells::{place_near, settle_overflow};
use super::places::{announce, identity, resolve, resolve_page};
use super::tree::{Holder, Node, NodeId, Tree};
use super::words::{EditLabel, EditSaid};
use super::{ArrangeRefusal, Arrangement, ItemAddress, PageAddress};
use crate::config::settings::{BackupPin, StoreOperation};
use crate::config::start::StartRecords;
use crate::config::start::size::TileSize;

/// Delete a page; its `config.ini` tiles move to the first page, or on to a
/// later one with room. Refused when only a page made again would hold them.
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
    let kept: Vec<Node> = page.children.into_iter().flat_map(launcher_tiles).collect();
    let moved = !kept.is_empty();
    for node in kept {
        tree.pages[0].children.push(node);
        let last = tree.pages[0].children.len() - 1;
        // With no free cell it waits for the overflow to carry it on.
        let _ = super::cells::place_free(tree, Holder::page(0), last);
    }
    let pages = tree.pages.len();
    let cascaded = if moved {
        settle_overflow(tree, 0)
    } else {
        Vec::new()
    };
    if tree.pages.len() > pages {
        return Err(ArrangeRefusal::LauncherNoRoom);
    }
    let mut applied = Applied::labelled(EditLabel::DeletePage(index + 1));
    let said = moved.then_some(EditSaid::LaunchersMovedToFirstPage);
    applied.announcement = announce(tree, said, &cascaded);
    if applied.announcement.is_empty() {
        applied.announcement = vec![EditSaid::DeletedPage(index + 1)];
    }
    applied.page = Some(index.min(tree.pages.len() - 1));
    Ok(applied)
}

/// The `config.ini` launchers' tiles `node` holds, wherever in it, each with
/// no cell, a group's at medium size.
fn launcher_tiles(node: Node) -> Vec<Node> {
    match node {
        Node::Tile(mut tile) if tile.locked => {
            tile.cell = None;
            vec![Node::Tile(tile)]
        }
        Node::Folder(folder) => folder
            .children
            .into_iter()
            .filter(|tile| tile.locked)
            .map(|mut tile| {
                tile.size = TileSize::Medium;
                tile.cell = None;
                Node::Tile(tile)
            })
            .collect(),
        Node::Panel(panel) => panel
            .tabs
            .into_iter()
            .flat_map(|tab| tab.children)
            .flat_map(launcher_tiles)
            .collect(),
        Node::Tile(_) | Node::Label(_) => Vec::new(),
    }
}

/// Take a group apart, as one step: its tiles go back to its page or tab at
/// their own sizes, each in the free cell nearest the group's place, the
/// group's own cells first freed; what a tab has no room for goes to its
/// page, near the panel, and what a page has no room for goes on to the next
/// page with room. A tile whose launcher is gone goes back unseen.
pub(super) fn ungroup(tree: &mut Tree, address: &ItemAddress) -> Result<Applied, ArrangeRefusal> {
    let path = resolve(tree, address)?;
    let is_group = matches!(tree.item(path), Some(Node::Folder(_)));
    if path.inner.is_some() || !is_group {
        return Err(ArrangeRefusal::NotAllowed);
    }
    let (_, name) = identity(tree, path);
    let Node::Folder(folder) = detach(tree, path) else {
        return Err(ArrangeRefusal::NotAllowed);
    };
    let anchor = folder.cell.map_or((0, 0), |cell| (cell.column, cell.row));
    let page = path.page;
    let (holder, _) = path.holder();
    let panel_anchor = tree.pages[page]
        .children
        .get(path.child)
        .and_then(Node::cell)
        .filter(|_| holder.tab.is_some())
        .map(|cell| (cell.column, cell.row));
    let mut shown: Vec<NodeId> = Vec::new();
    for mut tile in folder.children {
        tile.cell = None;
        let hidden = tile.hidden;
        let id = tile.id.clone();
        let Some((children, _)) = tree.children_mut(holder) else {
            return Err(ArrangeRefusal::Stale);
        };
        children.push(Node::Tile(tile));
        let last = children.len() - 1;
        if hidden {
            continue;
        }
        shown.push(id);
        // With no free cell a tab sends it to its page, where it waits for
        // the overflow to carry it on when the page has none either.
        if place_near(tree, holder, last, anchor).is_none() {
            if let Some(panel_anchor) = panel_anchor {
                let node = tree.children_mut(holder).map(|(children, _)| children.remove(last));
                tree.pages[page].children.extend(node);
                let on_page = tree.pages[page].children.len() - 1;
                let _ = place_near(tree, Holder::page(page), on_page, panel_anchor);
            }
        }
    }
    let cascaded = settle_overflow(tree, page);
    let mut applied = Applied::labelled(EditLabel::Ungroup(name.clone()));
    let said = EditSaid::Ungrouped {
        name,
        count: shown.len(),
        page: page + 1,
    };
    applied.announcement = announce(tree, Some(said), &cascaded);
    match shown.first() {
        Some(first) => focus_on(tree, first, &mut applied),
        None => applied.page = Some(page),
    }
    Ok(applied)
}

/// Put the picked tiles in a new medium folder where the first of them is.
pub(super) fn folder_from_selection(
    tree: &mut Tree,
    items: &[ItemAddress],
) -> Result<Applied, ArrangeRefusal> {
    let mut ids: Vec<NodeId> = Vec::new();
    for address in items {
        let path = resolve(tree, address)?;
        let is_page_tile = path.inner.is_none() && matches!(tree.item(path), Some(Node::Tile(_)));
        if is_page_tile {
            ids.push(identity(tree, path).0);
        }
    }
    if ids.len() < 2 {
        return Err(ArrangeRefusal::NotAllowed);
    }
    let folder = make_folder(tree, &ids[0], &ids[1], Some(TileSize::Medium.footprint()))?;
    for id in &ids[2..] {
        let path = find(tree, id).ok_or(ArrangeRefusal::Stale)?;
        move_into_folder(tree, path, &folder, None)?;
    }
    let mut applied = Applied::labelled(EditLabel::FolderFromTiles(ids.len()));
    applied.announcement = vec![EditSaid::MadeFolderFromTiles(ids.len())];
    focus_on(tree, &folder, &mut applied);
    applied.to_name = applied.focus.clone();
    Ok(applied)
}

/// Remove every record of a layout class, of any health.
pub(super) fn reset(records: &StartRecords) -> Arrangement {
    let mut operations: Vec<StoreOperation> = Vec::new();
    for name in &records.span_names {
        let operation = StoreOperation::RemoveRecord {
            section: name.to_ascii_lowercase(),
        };
        if crate::config::start::is_layout_record(name) && !operations.contains(&operation) {
            operations.push(operation);
        }
    }
    Arrangement {
        operations,
        label: EditLabel::Reset,
        announcement: vec![EditSaid::StartReset],
        pin: Some(BackupPin::BeforeReset),
        page: Some(0),
        focus: None,
        to_name: None,
        to_name_tab: None,
    }
}
