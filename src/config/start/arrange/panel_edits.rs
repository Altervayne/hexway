//! The edits only a tab panel takes: a new panel landing on a page with one
//! tab, a tab added, renamed (through the one normalization) or moved, an
//! item put into a tab, a panel resized no smaller than what its tabs hold,
//! and a tab or a whole panel taken apart. Taking one apart never loses an
//! item: each goes back on the panel's page at the free cell nearest the
//! panel, and what finds no room goes on to the next page with room. A
//! panel's only tab goes only with the panel.

// -- Crate Imports --
use super::cells::{place_at, place_free, place_near, settle_overflow};
use super::edits::{Applied, focus_on};
use super::operations::{NodePath, detach, find};
use super::paging::land;
use super::places::{announce, identity, resolve};
use super::tree::{Holder, Node, NodeId, PanelNode, TabNode, Tree};
use super::words::{EditLabel, EditSaid};
use super::{ArrangeRefusal, ItemAddress, TabAddress};
use crate::config::start::default_name::{DefaultName, ItemName};
use crate::config::start::footprint::{Footprint, PANEL_FOOTPRINTS};
use crate::config::start::grid::Anchor;
use crate::config::start::panel::{normalize_tab_name, tab_grid};
use crate::config::start::size::TileSize;

/// A new panel of the default size holding one tab with no name of its
/// own, its name field opened on that tab.
pub(super) fn add_panel(tree: &mut Tree, page: usize, cell: Option<Anchor>) -> Result<Applied, ArrangeRefusal> {
    let id = tree.fresh();
    let tab = tree.fresh();
    let panel = PanelNode {
        id: id.clone(),
        stored: None,
        size: PANEL_FOOTPRINTS.default,
        tabs: vec![empty_tab(tab.clone())],
        cell: None,
    };
    land(tree, Node::Panel(panel), page, cell);
    let mut applied = Applied::labelled(EditLabel::AddPanel);
    focus_on(tree, &id, &mut applied);
    applied.to_name_tab = new_tab(&applied, 0, tab);
    Ok(applied)
}

/// A new last tab in the panel `panel` names, its name field opened on it.
pub(super) fn add_tab(tree: &mut Tree, panel: &ItemAddress) -> Result<Applied, ArrangeRefusal> {
    let path = resolve(tree, panel)?;
    let tab = tree.fresh();
    let Some(Node::Panel(node)) = tree.item_mut(path).filter(|_| path.inner.is_none()) else {
        return Err(ArrangeRefusal::NotAllowed);
    };
    node.tabs.push(empty_tab(tab.clone()));
    let (index, id) = (node.tabs.len() - 1, node.id.clone());
    let mut applied = Applied::labelled(EditLabel::AddTab);
    focus_on(tree, &id, &mut applied);
    applied.to_name_tab = new_tab(&applied, index, tab);
    Ok(applied)
}

fn empty_tab(id: NodeId) -> TabNode {
    TabNode {
        id,
        stored: None,
        name: None,
        children: Vec::new(),
    }
}

/// The address of tab `index` of the panel `applied` looks at, for its name
/// field.
fn new_tab(applied: &Applied, index: usize, tab: NodeId) -> Option<(TabAddress, NodeId)> {
    let panel = applied.focus.clone()?;
    Some((
        TabAddress {
            panel,
            index,
            record: None,
        },
        tab,
    ))
}

/// The path of the panel `tab` names, and the tab's place, checked against
/// the record expected there.
fn resolve_tab(tree: &Tree, tab: &TabAddress) -> Result<(NodePath, usize), ArrangeRefusal> {
    let path = resolve(tree, &tab.panel)?;
    let Some(Node::Panel(panel)) = tree.item(path).filter(|_| path.inner.is_none()) else {
        return Err(ArrangeRefusal::Stale);
    };
    let found = panel.tabs.get(tab.index).ok_or(ArrangeRefusal::Stale)?;
    let matches = match (&found.id, &tab.record) {
        (NodeId::Record(record), Some(expected)) => record.eq_ignore_ascii_case(expected),
        (NodeId::Fresh(_), None) => true,
        _ => false,
    };
    matches.then_some((path, tab.index)).ok_or(ArrangeRefusal::Stale)
}

fn panel_at(tree: &mut Tree, path: NodePath) -> Result<&mut PanelNode, ArrangeRefusal> {
    match tree.item_mut(path) {
        Some(Node::Panel(panel)) => Ok(panel),
        _ => Err(ArrangeRefusal::Stale),
    }
}

/// A tab's name as an edit names it: its own, or the one Hexway words by
/// its place.
fn tab_name(tab: &TabNode, index: usize) -> ItemName {
    match &tab.name {
        Some(name) => ItemName::Own(name.clone()),
        None => ItemName::Default(DefaultName::UnnamedTab(index + 1)),
    }
}

/// A tab's new name; an empty one gives it back the name Hexway words.
pub(super) fn rename_tab(tree: &mut Tree, tab: &TabAddress, name: &str) -> Result<Applied, ArrangeRefusal> {
    let (path, index) = resolve_tab(tree, tab)?;
    let panel = panel_at(tree, path)?;
    let old = tab_name(&panel.tabs[index], index);
    let name = Some(normalize_tab_name(name)).filter(|name| !name.is_empty());
    if panel.tabs[index].name == name {
        return Err(ArrangeRefusal::NothingChanged);
    }
    panel.tabs[index].name = name;
    // The focus stays where it is, on the pill or wherever else.
    Ok(Applied::labelled(EditLabel::RenameTab(old)))
}

/// A tab to place `to` among its panel's tabs.
pub(super) fn move_tab(tree: &mut Tree, tab: &TabAddress, to: usize) -> Result<Applied, ArrangeRefusal> {
    let (path, index) = resolve_tab(tree, tab)?;
    let panel = panel_at(tree, path)?;
    if to >= panel.tabs.len() || to == index {
        return Err(ArrangeRefusal::NotAllowed);
    }
    let name = tab_name(&panel.tabs[index], index);
    let moved = panel.tabs.remove(index);
    panel.tabs.insert(to, moved);
    // The focus stays where it is, on the pill or wherever else.
    Ok(Applied::labelled(EditLabel::MoveTab(name)))
}

/// A panel at `size`, held inside its bounds; refused when a tab's item
/// would leave the tab's grid.
pub(super) fn resize_panel(panel: &mut PanelNode, size: Footprint) -> Result<(), ArrangeRefusal> {
    let size = PANEL_FOOTPRINTS.clamp(size);
    let grid = tab_grid(size);
    let holds = panel
        .tabs
        .iter()
        .flat_map(|tab| tab.children.iter())
        .filter_map(Node::cell)
        .all(|cell| grid.holds(cell));
    if !holds {
        return Err(ArrangeRefusal::TooSmall);
    }
    panel.size = size;
    Ok(())
}

/// Put the item `item` names into the tab `tab` names: at `cell` of the
/// tab's grid, pushing what it covers, or at its first free cell. A panel
/// never goes into a tab; a tile taken out of a group is medium.
pub(super) fn place_in_tab(
    tree: &mut Tree,
    item: &ItemAddress,
    tab: &TabAddress,
    cell: Option<Anchor>,
) -> Result<Applied, ArrangeRefusal> {
    let path = resolve(tree, item)?;
    let (panel_path, index) = resolve_tab(tree, tab)?;
    if path.inner.is_none() && matches!(tree.item(path), Some(Node::Panel(_))) {
        return Err(ArrangeRefusal::NotAllowed);
    }
    let (id, name) = identity(tree, path);
    let panel_id = tree.item(panel_path).map(|panel| panel.id().clone()).ok_or(ArrangeRefusal::Stale)?;
    let tab_name = match tree.item(panel_path) {
        Some(Node::Panel(panel)) => tab_name(&panel.tabs[index], index),
        _ => return Err(ArrangeRefusal::Stale),
    };
    let within = path.tab.is_some_and(|(at, _)| at == index) && path.page == panel_path.page && path.child == panel_path.child;
    let mut node = detach(tree, path);
    if path.inner.is_some() {
        if let Node::Tile(tile) = &mut node {
            tile.size = TileSize::Medium;
        }
    }
    let vacated = node.cell().filter(|_| within && path.inner.is_none());
    let panel_path = find(tree, &panel_id).ok_or(ArrangeRefusal::Stale)?;
    let holder = Holder {
        page: panel_path.page,
        tab: Some((panel_path.child, index)),
    };
    let (children, _) = tree.children_mut(holder).ok_or(ArrangeRefusal::Stale)?;
    children.push(node);
    let last = children.len() - 1;
    match cell {
        Some(cell) => place_at(tree, holder, last, cell, vacated)?,
        None => place_free(tree, holder, last)?,
    };
    let label = match within {
        true => EditLabel::Move(name),
        false => EditLabel::MoveInto { name, folder: tab_name },
    };
    let mut applied = Applied::labelled(label);
    focus_on(tree, &id, &mut applied);
    Ok(applied)
}

/// Take a tab apart: its items go back on its page; the only tab takes its
/// panel with it.
pub(super) fn remove_tab(tree: &mut Tree, tab: &TabAddress) -> Result<Applied, ArrangeRefusal> {
    let (path, index) = resolve_tab(tree, tab)?;
    let panel = panel_at(tree, path)?;
    if panel.tabs.len() <= 1 {
        return remove_panel(tree, path);
    }
    let name = tab_name(&panel.tabs[index], index);
    let taken = panel.tabs.remove(index);
    let (id, anchor) = (panel.id.clone(), panel.cell.map_or((0, 0), |cell| (cell.column, cell.row)));
    let (count, pages, cascaded) = put_back(tree, path.page, vec![taken], anchor);
    let mut applied = Applied::labelled(EditLabel::RemoveTab(name.clone()));
    let said = EditSaid::RemovedTab {
        name,
        count,
        page: pages.first().map_or(path.page, |page| *page) + 1,
    };
    applied.announcement = announce(tree, Some(said), &cascaded);
    focus_on(tree, &id, &mut applied);
    Ok(applied)
}

/// Take the panel at `path` apart: every tab's items go back on its page,
/// tab by tab, in order.
pub(super) fn remove_panel(tree: &mut Tree, path: NodePath) -> Result<Applied, ArrangeRefusal> {
    let Node::Panel(panel) = detach(tree, path) else {
        return Err(ArrangeRefusal::NotAllowed);
    };
    let anchor = panel.cell.map_or((0, 0), |cell| (cell.column, cell.row));
    // The pages it names already say where everything went.
    let (count, pages, _) = put_back(tree, path.page, panel.tabs, anchor);
    let mut applied = Applied::labelled(EditLabel::RemovePanel);
    let said = EditSaid::RemovedPanel {
        count,
        pages: pages.iter().map(|page| page + 1).collect(),
    };
    applied.announcement = vec![said];
    applied.page = Some(path.page.min(tree.pages.len() - 1));
    Ok(applied)
}

/// Put every child of `tabs` back on page `page`: each shown one at the
/// free cell nearest `anchor`, a tile whose launcher is gone kept there
/// unseen, and what finds no room on to the next page with room. Returns
/// how many shown items went back, the pages they landed on in order, and
/// those carried past the page.
fn put_back(
    tree: &mut Tree,
    page: usize,
    tabs: Vec<TabNode>,
    anchor: Anchor,
) -> (usize, Vec<usize>, Vec<(NodeId, usize)>) {
    let mut shown: Vec<NodeId> = Vec::new();
    for mut node in tabs.into_iter().flat_map(|tab| tab.children) {
        node.set_cell(None);
        let hidden = node.is_hidden();
        let id = node.id().clone();
        tree.pages[page].children.push(node);
        if !hidden {
            shown.push(id);
            let last = tree.pages[page].children.len() - 1;
            // With no free cell it waits for the overflow to carry it on.
            let _ = place_near(tree, Holder::page(page), last, anchor);
        }
    }
    let cascaded = settle_overflow(tree, page);
    let mut pages: Vec<usize> = shown
        .iter()
        .filter_map(|id| find(tree, id).map(|path| path.page))
        .collect();
    pages.sort_unstable();
    pages.dedup();
    (shown.len(), pages, cascaded)
}
