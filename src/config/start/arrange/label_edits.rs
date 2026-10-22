//! The edits that make a group or a label, and those only a group or a label
//! takes: a new empty group or a new label landing on a page (the free place
//! nearest a cell asked for, else the first free one, else the next page
//! with room), a label's text and alignment, and the whole width of the grid.
//! A label's text is written through the one normalization; an empty text
//! keeps the one it had.

// -- Crate Imports --
use super::cells::place_at;
use super::edits::{Applied, focus_on};
use super::paging::land;
use super::places::{identity, resolve};
use super::tree::{FolderNode, LabelNode, Node, Tree};
use super::words::EditLabel;
use super::{ArrangeRefusal, ItemAddress};
use crate::config::start::footprint::{Footprint, GROUP_FOOTPRINTS, LABEL_FOOTPRINTS, PANEL_FOOTPRINTS};
use crate::config::start::grid::Anchor;
use crate::config::start::label::{LabelAlign, normalize_label_text};

/// A new empty group of the default size, named for its name field.
pub(super) fn add_group(tree: &mut Tree, page: usize, cell: Option<Anchor>) -> Result<Applied, ArrangeRefusal> {
    let id = tree.fresh();
    let folder = FolderNode {
        id: id.clone(),
        stored: None,
        size: GROUP_FOOTPRINTS.default,
        name: None,
        children: Vec::new(),
        cell: None,
    };
    land(tree, Node::Folder(folder), page, cell);
    let mut applied = Applied::labelled(EditLabel::AddGroup);
    focus_on(tree, &id, &mut applied);
    applied.to_name = applied.focus.clone();
    Ok(applied)
}

/// A new label holding `text`, named for its name field.
pub(super) fn add_label(
    tree: &mut Tree,
    page: usize,
    cell: Option<Anchor>,
    text: &str,
) -> Result<Applied, ArrangeRefusal> {
    let id = tree.fresh();
    let text = normalize_label_text(text);
    let label = LabelNode {
        id: id.clone(),
        stored: None,
        size: LABEL_FOOTPRINTS.default,
        text: Some(text).filter(|text| !text.is_empty()),
        align: LabelAlign::default(),
        cell: None,
    };
    land(tree, Node::Label(label), page, cell);
    let mut applied = Applied::labelled(EditLabel::AddLabel);
    focus_on(tree, &id, &mut applied);
    applied.to_name = applied.focus.clone();
    Ok(applied)
}

/// A label's new text; an empty one keeps the text it had.
pub(super) fn set_label_text(label: &mut LabelNode, text: &str) -> Result<(), ArrangeRefusal> {
    let text = normalize_label_text(text);
    if text.is_empty() || label.text.as_deref() == Some(text.as_str()) {
        return Err(ArrangeRefusal::NothingChanged);
    }
    label.text = Some(text);
    Ok(())
}

/// Where a label's text sits.
pub(super) fn align_label(tree: &mut Tree, item: &ItemAddress, align: LabelAlign) -> Result<Applied, ArrangeRefusal> {
    let path = resolve(tree, item)?;
    let (id, name) = identity(tree, path);
    let Some(Node::Label(label)) = tree.item_mut(path) else {
        return Err(ArrangeRefusal::NotAllowed);
    };
    if label.align == align {
        return Err(ArrangeRefusal::NothingChanged);
    }
    label.align = align;
    let mut applied = Applied::labelled(EditLabel::Align(name));
    focus_on(tree, &id, &mut applied);
    Ok(applied)
}

/// A group or a label across the whole width of the grid it sits on, the
/// page's or its tab's, from the first column, its rows kept, pushing what
/// it covers as a resize does.
pub(super) fn full_width(tree: &mut Tree, item: &ItemAddress) -> Result<Applied, ArrangeRefusal> {
    let path = resolve(tree, item)?;
    if path.inner.is_some() {
        return Err(ArrangeRefusal::NotAllowed);
    }
    let (holder, index) = path.holder();
    let width = tree.children(holder).ok_or(ArrangeRefusal::Stale)?.1.columns;
    let (id, name) = identity(tree, path);
    let node = tree.item_mut(path).ok_or(ArrangeRefusal::Stale)?;
    let before = node.cell();
    let row = before.map_or(0, |cell| cell.row);
    let size = match node {
        Node::Folder(folder) => {
            folder.size = GROUP_FOOTPRINTS.clamp(Footprint::new(width, folder.size.rows));
            folder.size
        }
        Node::Label(label) => {
            label.size = LABEL_FOOTPRINTS.clamp(Footprint::new(width, label.size.rows));
            label.size
        }
        Node::Panel(panel) => {
            panel.size = PANEL_FOOTPRINTS.clamp(Footprint::new(width, panel.size.rows));
            panel.size
        }
        Node::Tile(_) => return Err(ArrangeRefusal::NotAllowed),
    };
    if before.is_some_and(|cell| cell.column == 0 && (cell.columns, cell.rows) == size.cells()) {
        return Err(ArrangeRefusal::NothingChanged);
    }
    place_at(tree, holder, index, (0, row), before)?;
    let mut applied = Applied::labelled(EditLabel::Resize { name, size });
    applied.announcement = super::places::announce(tree, None, &[]);
    focus_on(tree, &id, &mut applied);
    Ok(applied)
}
