//! One layout edit applied to the tree: the places it names checked against
//! what is there, the operation run, and what the step says about itself (its
//! label, what Start announces, and where Start looks afterwards).

// -- Crate Imports --
use super::cells::place_at;
use super::label_edits::{add_group, add_label, align_label, full_width, set_label_text};
use super::operations::{detach, make_folder, move_into_folder, place_on_page};
use super::page_edits::{delete_page, folder_from_selection, ungroup};
use super::paging::{add_page, land};
use super::panel_edits::{add_panel, add_tab, move_tab, place_in_tab, remove_panel, remove_tab, rename_tab, resize_panel};
use super::places::{address_of, announce, identity, locks, resolve, resolve_page};
use super::tree::{Node, NodeId, TileNode, Tree};
use super::words::{EditLabel, EditSaid};
use super::{ArrangeRefusal, ItemAddress, LayoutEdit, TabAddress};
use crate::config::start::appearance::TileAppearance;
use crate::config::start::footprint::{GROUP_FOOTPRINTS, LABEL_FOOTPRINTS};
use crate::config::start::size::TileSize;

/// What an applied edit says about itself.
pub(super) struct Applied {
    pub(super) label: EditLabel,
    pub(super) announcement: Vec<EditSaid>,
    pub(super) page: Option<usize>,
    pub(super) focus: Option<ItemAddress>,
    pub(super) to_name: Option<ItemAddress>,
    /// The node `focus` names, so its record can be filled in once written.
    pub(super) focus_id: Option<NodeId>,
    /// A tab the edit made, in the panel `focus` names, and its node.
    pub(super) to_name_tab: Option<(TabAddress, NodeId)>,
}

impl Applied {
    pub(super) fn labelled(label: EditLabel) -> Applied {
        Applied {
            label,
            announcement: Vec::new(),
            page: None,
            focus: None,
            to_name: None,
            focus_id: None,
            to_name_tab: None,
        }
    }
}

/// Apply `edit` to `tree`.
pub(super) fn apply(tree: &mut Tree, edit: &LayoutEdit) -> Result<Applied, ArrangeRefusal> {
    match edit {
        LayoutEdit::Place { item, page, cell } => {
            let path = resolve(tree, item)?;
            let (_, name) = identity(tree, path);
            let id = place_on_page(tree, path, *page, *cell)?;
            // Sent to another page's first free cell, it says where it went.
            let landed = (*page).min(tree.pages.len().saturating_sub(1));
            let sent = cell.is_none() && path.page != landed;
            let said = sent.then(|| EditSaid::MovedToPage { name: name.clone(), others: 0, page: landed + 1 });
            let mut applied = Applied::labelled(EditLabel::Move(name));
            applied.announcement = announce(tree, said, &[]);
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
            move_into_folder(tree, path, &folder_id, *index)?;
            let added = path.holder() != folder_path.holder();
            let said = added.then(|| EditSaid::AddedTo {
                name: name.clone(),
                folder: folder_name.clone(),
            });
            let mut applied = Applied::labelled(EditLabel::MoveInto {
                name,
                folder: folder_name,
            });
            applied.announcement = announce(tree, said, &[]);
            focus_on(tree, &id, &mut applied);
            Ok(applied)
        }
        LayoutEdit::MakeFolder { target, dragged } => {
            let target_path = resolve(tree, target)?;
            let dragged_path = resolve(tree, dragged)?;
            let (target_id, target_name) = identity(tree, target_path);
            let (dragged_id, dragged_name) = identity(tree, dragged_path);
            let folder = make_folder(tree, &target_id, &dragged_id, None)?;
            let said = EditSaid::MadeFolderOf {
                target: target_name.clone(),
                dragged: dragged_name.clone(),
            };
            let mut applied = Applied::labelled(EditLabel::MakeFolder {
                target: target_name,
                dragged: dragged_name,
            });
            applied.announcement = announce(tree, Some(said), &[]);
            focus_on(tree, &folder, &mut applied);
            applied.to_name = applied.focus.clone();
            Ok(applied)
        }
        LayoutEdit::FolderFromSelection { items } => folder_from_selection(tree, items),
        LayoutEdit::Ungroup { item } => ungroup(tree, item),
        LayoutEdit::AddGroup { page, cell } => add_group(tree, *page, *cell),
        LayoutEdit::AddLabel { page, cell, text } => add_label(tree, *page, *cell, text),
        LayoutEdit::AlignLabel { item, align } => align_label(tree, item, *align),
        LayoutEdit::FullWidth { item } => full_width(tree, item),
        LayoutEdit::AddPanel { page, cell } => add_panel(tree, *page, *cell),
        LayoutEdit::AddTab { panel } => add_tab(tree, panel),
        LayoutEdit::RenameTab { tab, name } => rename_tab(tree, tab, name),
        LayoutEdit::MoveTab { tab, to } => move_tab(tree, tab, *to),
        LayoutEdit::RemoveTab { tab } => remove_tab(tree, tab),
        LayoutEdit::PlaceInTab { item, tab, cell } => place_in_tab(tree, item, tab, *cell),
        LayoutEdit::Remove { item } => {
            let path = resolve(tree, item)?;
            if matches!(tree.item(path), Some(Node::Panel(_))) && path.inner.is_none() {
                return remove_panel(tree, path);
            }
            let (_, name) = identity(tree, path);
            if locks(tree, path) {
                return Err(ArrangeRefusal::Locked);
            }
            let taken = detach(tree, path);
            let (said, label) = match &taken {
                Node::Folder(folder) => (
                    EditSaid::UnpinnedFolder {
                        name: name.clone(),
                        apps: folder.children.iter().filter(|tile| !tile.hidden).count(),
                    },
                    EditLabel::Unpin(name),
                ),
                Node::Label(label) if label.text.is_none() => (EditSaid::RemovedDivider, EditLabel::RemoveDivider),
                Node::Label(_) => (EditSaid::RemovedLabel(name.clone()), EditLabel::RemoveLabel(name)),
                Node::Tile(_) | Node::Panel(_) => (EditSaid::Unpinned(name.clone()), EditLabel::Unpin(name)),
            };
            let mut applied = Applied::labelled(label);
            applied.announcement = announce(tree, Some(said), &[]);
            applied.page = Some(path.page.min(tree.pages.len() - 1));
            Ok(applied)
        }
        LayoutEdit::Resize { item, size } => {
            let path = resolve(tree, item)?;
            if path.inner.is_some() {
                return Err(ArrangeRefusal::NotAllowed);
            }
            let (id, name) = identity(tree, path);
            let node = tree.item_mut(path).ok_or(ArrangeRefusal::Stale)?;
            let before = node.cell();
            let anchor = before.map_or((0, 0), |cell| (cell.column, cell.row));
            // A tile keeps its four sizes; a group, a label and a panel stay
            // inside their bounds, a panel never smaller than its tabs hold.
            match node {
                Node::Tile(tile) => tile.size = TileSize::of_footprint(*size).ok_or(ArrangeRefusal::NotAllowed)?,
                Node::Folder(folder) => folder.size = GROUP_FOOTPRINTS.clamp(*size),
                Node::Label(label) => label.size = LABEL_FOOTPRINTS.clamp(*size),
                Node::Panel(panel) => resize_panel(panel, *size)?,
            }
            let size = node.footprint();
            let (holder, index) = path.holder();
            // Grown, it pushes as a drop does, shifted inward at the edge.
            place_at(tree, holder, index, anchor, before)?;
            let mut applied = Applied::labelled(EditLabel::Resize { name, size });
            applied.announcement = announce(tree, None, &[]);
            focus_on(tree, &id, &mut applied);
            Ok(applied)
        }
        LayoutEdit::RenameItem { item, name } => {
            let path = resolve(tree, item)?;
            let (id, old_name) = identity(tree, path);
            let typed = name;
            let name = Some(name.trim().to_owned()).filter(|name| !name.is_empty());
            let mut label = EditLabel::Rename(old_name.clone());
            match (tree.item_mut(path).ok_or(ArrangeRefusal::Stale)?, path.inner) {
                (Node::Folder(folder), None) => folder.name = name,
                (Node::Folder(folder), Some(inner)) => {
                    rename_tile(&mut folder.children[inner], name)?
                }
                (Node::Tile(tile), _) => rename_tile(tile, name)?,
                (Node::Label(node), _) => {
                    set_label_text(node, typed)?;
                    label = EditLabel::EditText(old_name);
                }
                (Node::Panel(_), _) => return Err(ArrangeRefusal::NotAllowed),
            }
            let mut applied = Applied::labelled(label);
            focus_on(tree, &id, &mut applied);
            Ok(applied)
        }
        LayoutEdit::SetAppearance { item, appearance } => {
            let path = resolve(tree, item)?;
            let (id, name) = identity(tree, path);
            match (tree.item_mut(path).ok_or(ArrangeRefusal::Stale)?, path.inner) {
                (Node::Tile(tile), _) => tile.appearance = appearance.clone(),
                (Node::Folder(folder), Some(inner)) => {
                    folder.children[inner].appearance = appearance.clone();
                }
                (Node::Folder(_), None) | (Node::Label(_) | Node::Panel(_), _) => {
                    return Err(ArrangeRefusal::NotAllowed);
                }
            }
            let mut applied = Applied::labelled(EditLabel::ChangeLook(name));
            focus_on(tree, &id, &mut applied);
            Ok(applied)
        }
        LayoutEdit::RenamePage { page, name } => {
            let index = resolve_page(tree, page)?;
            tree.pages[index].name = Some(name.trim().to_owned()).filter(|name| !name.is_empty());
            let mut applied = Applied::labelled(EditLabel::RenamePage(index + 1));
            applied.page = Some(index);
            Ok(applied)
        }
        LayoutEdit::AddPage => {
            let index = add_page(tree, None);
            let mut applied = Applied::labelled(EditLabel::AddPage);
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
            let mut applied = Applied::labelled(EditLabel::MovePage {
                from: index + 1,
                to: to + 1,
            });
            applied.page = Some(*to);
            Ok(applied)
        }
        LayoutEdit::Pin {
            target,
            target_path,
            label,
            page,
            cell,
        } => {
            let id = tree.fresh();
            let tile = TileNode {
                id: id.clone(),
                stored: None,
                size: TileSize::Medium,
                name: None,
                shown_name: label.clone(),
                default_name: None,
                target: Some(target.clone()),
                target_path: target_path.clone(),
                locked: false,
                hidden: false,
                appearance: TileAppearance::default(),
                cell: None,
            };
            let landed = land(tree, Node::Tile(tile), *page, *cell);
            let mut applied = Applied::labelled(EditLabel::Pin(label.clone()));
            applied.announcement = vec![EditSaid::PinnedTo {
                label: label.clone(),
                page: landed + 1,
            }];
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
            Ok(Applied::labelled(EditLabel::RemoveEmptyPages))
        }
        LayoutEdit::Reset | LayoutEdit::SetAppIcon { .. } => Err(ArrangeRefusal::NotAllowed),
    }
}

/// Look at `id` afterwards.
pub(super) fn focus_on(tree: &Tree, id: &NodeId, applied: &mut Applied) {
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
