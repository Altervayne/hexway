//! A tab panel's node, built from the same tabs the shown layout reads
//! (`panel_slots`): each tab's children at the cells Start shows them at on
//! the tab's grid, the tiles whose launcher is gone kept in place, and the
//! tab a panel with no usable one shows, with no record, so the next edit
//! writes it. What a tab had no room for is the page's (`layout_slots`).

// -- Crate Imports --
use super::super::StartRecords;
use super::super::footprint::PANEL_FOOTPRINTS;
use super::super::panel_slots::panel_tabs;
use super::tree::{Node, NodeId, PanelNode, Stored, TabNode, Tree};
use super::tree_build::node_of;
use crate::config::config_file::LauncherEntry;

/// The node of the panel `record` (`container.<id>`).
pub(super) fn panel_node(
    records: &StartRecords,
    launchers: &[LauncherEntry],
    record: &str,
    tree: &mut Tree,
) -> Node {
    let id = record.strip_prefix("container.").unwrap_or(record);
    let written = records.containers.iter().find(|container| container.id == id);
    let Some(container) = written else {
        // A panel is only ever shown from its record; this keeps the one-tab
        // rule even so.
        let tab = TabNode {
            id: tree.fresh(),
            stored: None,
            name: None,
            children: Vec::new(),
        };
        return Node::Panel(PanelNode {
            id: NodeId::Record(record.to_owned()),
            stored: None,
            size: PANEL_FOOTPRINTS.default,
            tabs: vec![tab],
            cell: None,
        });
    };
    let (tabs, _) = panel_tabs(records, container, launchers);
    let tabs = tabs
        .into_iter()
        .map(|tab| {
            let children = tab
                .slots
                .into_iter()
                .map(|(slot, cell)| {
                    let mut node = node_of(records, launchers, slot, tree);
                    node.set_cell(cell);
                    node
                })
                .collect();
            let (id, stored, name) = match tab.record {
                Some(written) => (
                    NodeId::Record(format!("tab.{}", written.id)),
                    Some(Stored::placed(
                        format!("container.{}", written.container),
                        written.order,
                        container.size,
                        written.name.clone(),
                    )),
                    written.name,
                ),
                None => (tree.fresh(), None, None),
            };
            TabNode {
                id,
                stored,
                name,
                children,
            }
        })
        .collect();
    Node::Panel(PanelNode {
        id: NodeId::Record(record.to_owned()),
        stored: Some(Stored {
            cell: container.cell,
            ..Stored::placed(
                format!("page.{}", container.page),
                container.order,
                container.size,
                None,
            )
        }),
        size: container.size,
        tabs,
        cell: None,
    })
}
