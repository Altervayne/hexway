//! One layout edit applied to the tree: the places it names checked against
//! what is there, the operation run, and what the step says about itself (its
//! label, what Start announces, and where Start looks afterwards).

// -- Crate Imports --
use super::operations::{detach, find, make_folder, move_into_folder, move_to_page};
use super::paging::{add_page, cascade, pin};
use super::places::{address_of, announce, identity, locks, resolve, resolve_page};
use super::tree::{Node, NodeId, TileNode, Tree};
use super::{ArrangeRefusal, ItemAddress, LayoutEdit, PageAddress};
use crate::config::start::appearance::TileAppearance;
use crate::config::start::size::TileSize;

/// What an applied edit says about itself.
pub(super) struct Applied {
    pub(super) label: String,
    pub(super) announcement: Option<String>,
    pub(super) page: Option<usize>,
    pub(super) focus: Option<ItemAddress>,
    pub(super) made_folder: Option<ItemAddress>,
    /// The node `focus` names, so its record can be filled in once written.
    pub(super) focus_id: Option<NodeId>,
}

impl Applied {
    fn labelled(label: String) -> Applied {
        Applied {
            label,
            announcement: None,
            page: None,
            focus: None,
            made_folder: None,
            focus_id: None,
        }
    }
}

/// Apply `edit` to `tree`.
pub(super) fn apply(tree: &mut Tree, edit: &LayoutEdit) -> Result<Applied, ArrangeRefusal> {
    match edit {
        LayoutEdit::Move { item, page, index } => {
            let path = resolve(tree, item)?;
            let (id, name) = identity(tree, path);
            let (dissolved, cascaded) = move_to_page(tree, path, *page, *index);
            let mut applied = Applied::labelled(format!("move {name}"));
            applied.announcement = announce(tree, None, dissolved, &cascaded);
            focus_on(tree, &id, &mut applied);
            Ok(applied)
        }
        LayoutEdit::MoveIntoFolder {
            item,
            folder,
            index,
        } => {
            let path = resolve(tree, item)?;
            let folder_path = resolve(tree, folder)?;
            let (id, name) = identity(tree, path);
            let (folder_id, folder_name) = identity(tree, folder_path);
            let taken = move_into_folder(tree, path, &folder_id, *index)?;
            let mut applied = Applied::labelled(format!("move {name} into {folder_name}"));
            let added = (path.page, path.child) != (folder_path.page, folder_path.child);
            let said = added.then(|| format!("Added {name} to {folder_name}."));
            applied.announcement = announce(tree, said, taken.dissolved, &[]);
            focus_on(tree, &id, &mut applied);
            Ok(applied)
        }
        LayoutEdit::MakeFolder { target, dragged } => {
            let target_path = resolve(tree, target)?;
            let dragged_path = resolve(tree, dragged)?;
            let (target_id, target_name) = identity(tree, target_path);
            let (dragged_id, dragged_name) = identity(tree, dragged_path);
            let (folder, dissolved) = make_folder(tree, &target_id, &dragged_id)?;
            let mut applied =
                Applied::labelled(format!("make a folder of {target_name} and {dragged_name}"));
            let said = format!("Made a folder from {target_name} and {dragged_name}.");
            applied.announcement = announce(tree, Some(said), dissolved, &[]);
            focus_on(tree, &folder, &mut applied);
            applied.made_folder = applied.focus.clone();
            Ok(applied)
        }
        LayoutEdit::FolderFromSelection { items } => folder_from_selection(tree, items),
        LayoutEdit::Remove { item } => {
            let path = resolve(tree, item)?;
            let (_, name) = identity(tree, path);
            if locks(tree, path) {
                return Err(ArrangeRefusal::Locked);
            }
            let taken = detach(tree, path);
            let mut applied = Applied::labelled(format!("unpin {name}"));
            let said = match &taken.node {
                Node::Folder(folder) => format!(
                    "Unpinned {name} and its {} apps.",
                    folder.children.iter().filter(|tile| !tile.hidden).count()
                ),
                Node::Tile(_) => format!("Unpinned {name}."),
            };
            applied.announcement = announce(tree, Some(said), taken.dissolved, &[]);
            applied.page = Some(path.page.min(tree.pages.len() - 1));
            Ok(applied)
        }
        LayoutEdit::Resize { item, size } => {
            let path = resolve(tree, item)?;
            if path.inner.is_some() {
                return Err(ArrangeRefusal::NotAllowed);
            }
            let (id, name) = identity(tree, path);
            match &mut tree.pages[path.page].children[path.child] {
                Node::Tile(tile) => tile.size = *size,
                Node::Folder(_) if *size == TileSize::Small => {
                    return Err(ArrangeRefusal::NotAllowed);
                }
                Node::Folder(folder) => folder.size = *size,
            }
            let cascaded = cascade(tree, path.page);
            let mut applied = Applied::labelled(format!("resize {name} to {}", size.token()));
            applied.announcement = announce(tree, None, None, &cascaded);
            focus_on(tree, &id, &mut applied);
            Ok(applied)
        }
        LayoutEdit::RenameItem { item, name } => {
            let path = resolve(tree, item)?;
            let (id, old_name) = identity(tree, path);
            let name = Some(name.trim().to_owned()).filter(|name| !name.is_empty());
            let page = &mut tree.pages[path.page];
            match (&mut page.children[path.child], path.inner) {
                (Node::Folder(folder), None) => folder.name = name,
                (Node::Folder(folder), Some(inner)) => {
                    rename_tile(&mut folder.children[inner], name)?
                }
                (Node::Tile(tile), _) => rename_tile(tile, name)?,
            }
            let mut applied = Applied::labelled(format!("rename {old_name}"));
            focus_on(tree, &id, &mut applied);
            Ok(applied)
        }
        LayoutEdit::SetAppearance { item, appearance } => {
            let path = resolve(tree, item)?;
            let (id, name) = identity(tree, path);
            match (&mut tree.pages[path.page].children[path.child], path.inner) {
                (Node::Tile(tile), _) => tile.appearance = appearance.clone(),
                (Node::Folder(folder), Some(inner)) => {
                    folder.children[inner].appearance = appearance.clone();
                }
                (Node::Folder(_), None) => return Err(ArrangeRefusal::NotAllowed),
            }
            let mut applied = Applied::labelled(format!("change the look of {name}"));
            focus_on(tree, &id, &mut applied);
            Ok(applied)
        }
        LayoutEdit::RenamePage { page, name } => {
            let index = resolve_page(tree, page)?;
            tree.pages[index].name = Some(name.trim().to_owned()).filter(|name| !name.is_empty());
            let mut applied = Applied::labelled(format!("rename page {}", index + 1));
            applied.page = Some(index);
            Ok(applied)
        }
        LayoutEdit::AddPage => {
            let index = add_page(tree, None);
            let mut applied = Applied::labelled("add a page".to_owned());
            applied.page = Some(index);
            Ok(applied)
        }
        LayoutEdit::DeletePage { page } => delete_page(tree, page),
        LayoutEdit::MovePage { from, to } => {
            let index = resolve_page(tree, from)?;
            if *to >= tree.pages.len() || *to == index {
                return Err(ArrangeRefusal::NotAllowed);
            }
            let moved = tree.pages.remove(index);
            tree.pages.insert(*to, moved);
            let mut applied = Applied::labelled(format!("move page {} to {}", index + 1, to + 1));
            applied.page = Some(*to);
            Ok(applied)
        }
        LayoutEdit::Pin {
            target,
            target_path,
            label,
            page,
        } => {
            let id = tree.fresh();
            let tile = TileNode {
                id: id.clone(),
                stored: None,
                size: TileSize::Medium,
                name: None,
                shown_name: label.clone(),
                target: Some(target.clone()),
                target_path: target_path.clone(),
                locked: false,
                hidden: false,
                appearance: TileAppearance::default(),
            };
            let landed = pin(tree, tile, *page);
            let mut applied = Applied::labelled(format!("pin {label}"));
            applied.announcement = Some(format!("Pinned {label} to page {}.", landed + 1));
            focus_on(tree, &id, &mut applied);
            Ok(applied)
        }
        LayoutEdit::DropEmptyPages { keep } => {
            let mut removed = false;
            for index in (0..tree.pages.len()).rev() {
                let page = &tree.pages[index];
                let empty = page.children.is_empty() && page.name.is_none();
                if empty && Some(index) != *keep && tree.pages.len() > 1 {
                    tree.pages.remove(index);
                    removed = true;
                }
            }
            if !removed {
                return Err(ArrangeRefusal::NothingChanged);
            }
            Ok(Applied::labelled("remove empty pages".to_owned()))
        }
        LayoutEdit::Reset => Err(ArrangeRefusal::NotAllowed),
    }
}

fn focus_on(tree: &Tree, id: &NodeId, applied: &mut Applied) {
    applied.focus = address_of(tree, id);
    applied.focus_id = Some(id.clone());
    applied.page = applied.focus.as_ref().map(|address| address.page);
}

fn rename_tile(tile: &mut TileNode, name: Option<String>) -> Result<(), ArrangeRefusal> {
    if tile.locked {
        return Err(ArrangeRefusal::Locked);
    }
    tile.name = name;
    Ok(())
}

// ##############
// # Page edits #
// ##############

fn delete_page(tree: &mut Tree, address: &PageAddress) -> Result<Applied, ArrangeRefusal> {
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
    let mut applied = Applied::labelled(format!("delete page {}", index + 1));
    let said = moved.then(|| "Its config.ini tiles moved to the first page.".to_owned());
    applied.announcement = announce(tree, said, None, &cascaded)
        .or_else(|| Some(format!("Deleted page {}.", index + 1)));
    applied.page = Some(index.min(tree.pages.len() - 1));
    Ok(applied)
}

fn folder_from_selection(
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
    let mut applied = Applied::labelled(format!("put {} tiles in a folder", ids.len()));
    applied.announcement = Some(format!("Made a folder from {} tiles.", ids.len()));
    focus_on(tree, &folder, &mut applied);
    applied.made_folder = applied.focus.clone();
    Ok(applied)
}
