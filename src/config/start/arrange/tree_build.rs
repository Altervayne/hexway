//! Building the tree the edits run on from the records and the `config.ini`
//! launchers: the pages in order, each child from the same slot the shown
//! layout resolves from, the seed when the file holds no layout, the
//! launchers no tile names on the first page, and every page's cells as the
//! shown layout resolves them, a child with no room on its page on the page
//! it shows on.

// -- Crate Imports --
use super::super::StartRecords;
use super::super::appearance::TileAppearance;
use super::super::grid::Wanted;
use super::super::grid_pages::{distribute, resolve_pages};
use super::super::layout::{
    Slot, StartItem, StartTile, folder_slots, in_order, page_slots, unnamed_launchers,
};
use super::super::label::LabelAlign;
use super::super::seed::seed_tiles;
use super::super::size::TileSize;
use super::super::target::TileTarget;
use super::tree::{FolderNode, LabelNode, Node, NodeId, PageNode, Stored, TileNode, Tree};
use super::tree_panels::panel_node;
use crate::config::config_file::LauncherEntry;

/// The tree `records` and the `config.ini` launchers make.
pub(super) fn build_tree(records: &StartRecords, launchers: &[LauncherEntry]) -> Tree {
    let mut tree = Tree {
        pages: Vec::new(),
        next_fresh: 0,
    };
    if records.has_layout {
        for page in in_order(&records.pages, |page| page.order) {
            let children = page_slots(records, &page.id, launchers)
                .into_iter()
                .map(|(slot, _)| node_of(records, launchers, slot, &mut tree))
                .collect();
            tree.pages.push(PageNode {
                id: NodeId::Record(format!("page.{}", page.id)),
                stored: Some(Stored::placed(
                    String::new(),
                    page.order,
                    TileSize::Medium.footprint(),
                    page.name.clone(),
                )),
                name: page.name.clone(),
                children,
            });
        }
    } else {
        let id = tree.fresh();
        // The seed's names are Hexway's, so it is written without them: each
        // tile then shows its app's or its action's own name, in the language
        // of the moment.
        let children = seed_tiles()
            .into_iter()
            .map(|tile| Node::Tile(tile_node(records, tile, &mut tree)))
            .collect();
        tree.pages.push(PageNode {
            id,
            stored: None,
            name: None,
            children,
        });
    }
    if tree.pages.is_empty() {
        let id = tree.fresh();
        tree.pages.push(PageNode {
            id,
            stored: None,
            name: None,
            children: Vec::new(),
        });
    }
    for launcher in unnamed_launchers(records, launchers) {
        let tile = StartTile {
            size: TileSize::Medium,
            label: launcher.label.clone(),
            target: Some(TileTarget::Launcher(launcher.section_name.to_lowercase())),
            locked: true,
            record: None,
            label_from_app: false,
            default_name: None,
            target_path: None,
            appearance: TileAppearance::default(),
        };
        let node = Node::Tile(tile_node(records, tile, &mut tree));
        tree.pages[0].children.push(node);
    }
    place_pages(&mut tree);
    tree
}

/// The node a shown or hidden slot of a page or a tab stands for.
pub(super) fn node_of(
    records: &StartRecords,
    launchers: &[LauncherEntry],
    slot: Slot<StartItem>,
    tree: &mut Tree,
) -> Node {
    match slot {
        Slot::Hidden { record } => Node::Tile(hidden_node(records, &record)),
        Slot::Shown(StartItem::Tile(tile)) => Node::Tile(tile_node(records, tile, tree)),
        Slot::Shown(StartItem::Folder { size, record, .. }) => {
            let id = record.strip_prefix("folder.").unwrap_or(&record).to_owned();
            let folder = records.folders.iter().find(|folder| folder.id == id);
            let children = folder_slots(records, &id, launchers)
                .into_iter()
                .map(|slot| match slot {
                    Slot::Hidden { record } => hidden_node(records, &record),
                    Slot::Shown(tile) => tile_node(records, tile, tree),
                })
                .collect();
            Node::Folder(FolderNode {
                id: NodeId::Record(record),
                stored: folder.map(|folder| Stored {
                    cell: folder.cell,
                    ..Stored::placed(folder.parent.section(), folder.order, folder.size, folder.name.clone())
                }),
                size,
                name: folder.and_then(|folder| folder.name.clone()),
                children,
                cell: None,
            })
        }
        Slot::Shown(StartItem::Label(label)) => {
            let id = label.record.strip_prefix("label.").unwrap_or(&label.record).to_owned();
            let written = records.labels.iter().find(|written| written.id == id);
            Node::Label(LabelNode {
                id: NodeId::Record(label.record),
                stored: written.map(|written| Stored {
                    align: written.align,
                    cell: written.cell,
                    ..Stored::placed(written.parent.section(), written.order, written.size, written.text.clone())
                }),
                size: label.size,
                text: written.and_then(|written| written.text.clone()),
                align: label.align,
                cell: None,
            })
        }
        Slot::Shown(StartItem::Panel(panel)) => panel_node(records, launchers, &panel.record, tree),
    }
}

/// A shown tile's node: with its record's stored fields, or fresh.
fn tile_node(records: &StartRecords, tile: StartTile, tree: &mut Tree) -> TileNode {
    let stored = tile
        .record
        .as_deref()
        .and_then(|record| stored_tile(records, record));
    let id = match &tile.record {
        Some(record) => NodeId::Record(record.clone()),
        None => tree.fresh(),
    };
    // A tile in a folder shows as medium whatever its record says; the record
    // keeps its own size until an edit changes it.
    let size = stored
        .as_ref()
        .and_then(|stored| TileSize::of_footprint(stored.size))
        .unwrap_or(tile.size);
    TileNode {
        id,
        name: stored.as_ref().and_then(|stored| stored.name.clone()),
        stored,
        size,
        shown_name: tile.label,
        default_name: tile.default_name,
        target: tile.target,
        target_path: tile.target_path,
        locked: tile.locked,
        hidden: false,
        appearance: tile.appearance,
        cell: None,
    }
}

/// A tile whose launcher is gone: kept in place, never shown.
fn hidden_node(records: &StartRecords, record: &str) -> TileNode {
    let stored = stored_tile(records, record);
    TileNode {
        id: NodeId::Record(record.to_owned()),
        size: stored
            .as_ref()
            .and_then(|stored| TileSize::of_footprint(stored.size))
            .unwrap_or(TileSize::Medium),
        name: None,
        stored,
        shown_name: String::new(),
        default_name: None,
        target: None,
        target_path: None,
        locked: true,
        hidden: true,
        appearance: TileAppearance::default(),
        cell: None,
    }
}

fn stored_tile(records: &StartRecords, record: &str) -> Option<Stored> {
    let id = record.strip_prefix("tile.")?;
    let tile = records.tiles.iter().find(|tile| tile.id == id)?;
    Some(Stored {
        parent: tile.parent.section(),
        order: tile.order,
        size: tile.size.footprint(),
        name: tile.label.clone(),
        appearance: tile.appearance.clone(),
        align: LabelAlign::default(),
        cell: tile.cell,
    })
}

/// Give every shown child the cell it shows at, as the layout resolves it:
/// a child with no room on its page moves to the page it shows on, after
/// that page's own children, and the pages past the last that show such
/// children are added, unwritten. Hidden children stay where they are.
pub(super) fn place_pages(tree: &mut Tree) {
    let wanted: Vec<Vec<Wanted>> = tree
        .pages
        .iter()
        .map(|page| {
            page.children
                .iter()
                .filter(|child| !child.is_hidden())
                .map(|child| Wanted {
                    footprint: child.footprint(),
                    // A child a tab had no room for names a cell of the tab,
                    // none of the page.
                    cell: child
                        .stored()
                        .filter(|stored| !stored.parent.starts_with("tab."))
                        .and_then(|stored| stored.cell),
                    yields: matches!(child, Node::Tile(tile) if tile.locked),
                })
                .collect()
        })
        .collect();
    let cells = resolve_pages(&wanted);
    while tree.pages.len() < cells.pages {
        let id = tree.fresh();
        tree.pages.push(PageNode {
            id,
            stored: None,
            name: None,
            children: Vec::new(),
        });
    }
    // Each page's children, hidden ones apart, and the shown ones by page.
    let mut kept: Vec<Vec<Option<Node>>> = Vec::with_capacity(tree.pages.len());
    let mut shown: Vec<Vec<Node>> = Vec::with_capacity(tree.pages.len());
    for page in &mut tree.pages {
        let mut page_kept = Vec::new();
        let mut page_shown = Vec::new();
        for child in page.children.drain(..) {
            if child.is_hidden() {
                page_kept.push(Some(child));
            } else {
                page_kept.push(None);
                page_shown.push(child);
            }
        }
        kept.push(page_kept);
        shown.push(page_shown);
    }
    let stays: Vec<Vec<bool>> = cells
        .placed
        .iter()
        .enumerate()
        .map(|(page, placed)| placed.iter().map(|(to, _)| *to == page).collect())
        .chain(std::iter::repeat_with(Vec::new))
        .take(tree.pages.len())
        .collect();
    let mut placed = distribute(shown, &cells).into_iter();
    for ((page, page_kept), stays) in tree.pages.iter_mut().zip(kept).zip(stays) {
        let mut arriving = placed.next().unwrap_or_default().into_iter();
        let mut own = stays.into_iter();
        for slot in page_kept {
            match slot {
                Some(hidden) => page.children.push(hidden),
                None if own.next() == Some(true) => {
                    if let Some((mut node, cell)) = arriving.next() {
                        node.set_cell(Some(cell));
                        page.children.push(node);
                    }
                }
                None => {}
            }
        }
        for (mut node, cell) in arriving {
            node.set_cell(Some(cell));
            page.children.push(node);
        }
    }
}
