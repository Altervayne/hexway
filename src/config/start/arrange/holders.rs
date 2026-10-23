//! The grids of the tree the edits run on: each page, and each tab of a
//! panel on a page, by the same rules (`cells`), so an item is placed,
//! pushed and kept in reading order the same way wherever it sits.

// -- Crate Imports --
use super::tree::{Node, Tree};
use crate::config::start::grid::GridBounds;
use crate::config::start::panel::tab_grid;

/// Where a list of children sits on its own grid: a page, or one tab of the
/// tab panel at a place among the page's children (the panel's place, then
/// the tab's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Holder {
    pub(super) page: usize,
    pub(super) tab: Option<(usize, usize)>,
}

impl Holder {
    pub(super) fn page(page: usize) -> Holder {
        Holder { page, tab: None }
    }
}

impl Tree {
    /// The children `holder` names and the grid they sit on.
    pub(super) fn children(&self, holder: Holder) -> Option<(&Vec<Node>, GridBounds)> {
        let page = self.pages.get(holder.page)?;
        match holder.tab {
            None => Some((&page.children, self.page_bounds)),
            Some((panel, tab)) => match page.children.get(panel)? {
                Node::Panel(panel) => Some((&panel.tabs.get(tab)?.children, tab_grid(panel.size))),
                _ => None,
            },
        }
    }

    pub(super) fn children_mut(&mut self, holder: Holder) -> Option<(&mut Vec<Node>, GridBounds)> {
        let bounds = self.page_bounds;
        let page = self.pages.get_mut(holder.page)?;
        match holder.tab {
            None => Some((&mut page.children, bounds)),
            Some((panel, tab)) => match page.children.get_mut(panel)? {
                Node::Panel(panel) => {
                    let grid = tab_grid(panel.size);
                    Some((&mut panel.tabs.get_mut(tab)?.children, grid))
                }
                _ => None,
            },
        }
    }
}

/// Every grid of the tree: each page, then each tab of its panels.
pub(super) fn holders(tree: &Tree) -> Vec<Holder> {
    let mut holders = Vec::new();
    for (page, node) in tree.pages.iter().enumerate() {
        holders.push(Holder::page(page));
        for (panel, child) in node.children.iter().enumerate() {
            holders.extend((0..child.tabs().len()).map(|tab| Holder {
                page,
                tab: Some((panel, tab)),
            }));
        }
    }
    holders
}
