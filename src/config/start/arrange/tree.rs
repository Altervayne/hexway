//! The layout as the edits see it: every page, folder and tile in order,
//! each with the record it comes from and what that record stores, the tiles
//! with no record yet (the seed's, a launcher's no tile names), and the tiles
//! hidden because their launcher is gone, kept in place so renumbering a
//! parent never shifts them. It is built from the same slots the shown layout
//! resolves from, so a position Start shows is a position here.

// -- Crate Imports --
use super::super::StartRecords;
use super::super::appearance::TileAppearance;
use super::super::default_name::DefaultName;
use super::super::layout::{
    Slot, StartItem, StartTile, folder_slots, in_order, page_slots, unnamed_launchers,
};
use super::super::layout_records::TileParent;
use super::super::seed::seed_tiles;
use super::super::size::TileSize;
use super::super::target::TileTarget;
use crate::config::config_file::LauncherEntry;

// #########
// # Nodes #
// #########

/// A node's identity: the record it comes from, or a number for a node with
/// no record yet, unique within one tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum NodeId {
    Record(String),
    Fresh(u32),
}

/// What a record stores of a node's place and size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Stored {
    /// `page.<id>` or `folder.<id>`, lower case; empty for a page.
    pub(super) parent: String,
    pub(super) order: Option<u32>,
    pub(super) size: TileSize,
    /// The record's own `label` or `name`.
    pub(super) name: Option<String>,
    /// A tile record's look; the default for a page or a folder.
    pub(super) appearance: TileAppearance,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct TileNode {
    pub(super) id: NodeId,
    pub(super) stored: Option<Stored>,
    pub(super) size: TileSize,
    /// The record's own label, or none for the derived one.
    pub(super) name: Option<String>,
    /// What Start shows as its name: its own or derived one, unless Hexway
    /// words it.
    pub(super) shown_name: String,
    pub(super) default_name: Option<DefaultName>,
    pub(super) target: Option<TileTarget>,
    pub(super) target_path: Option<String>,
    pub(super) locked: bool,
    pub(super) hidden: bool,
    pub(super) appearance: TileAppearance,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct FolderNode {
    pub(super) id: NodeId,
    pub(super) stored: Option<Stored>,
    pub(super) size: TileSize,
    pub(super) name: Option<String>,
    pub(super) children: Vec<TileNode>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Node {
    Tile(TileNode),
    Folder(FolderNode),
}

impl Node {
    pub(super) fn id(&self) -> &NodeId {
        match self {
            Node::Tile(tile) => &tile.id,
            Node::Folder(folder) => &folder.id,
        }
    }

    pub(super) fn size(&self) -> TileSize {
        match self {
            Node::Tile(tile) => tile.size,
            Node::Folder(folder) => folder.size,
        }
    }

    pub(super) fn is_hidden(&self) -> bool {
        matches!(self, Node::Tile(tile) if tile.hidden)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct PageNode {
    pub(super) id: NodeId,
    pub(super) stored: Option<Stored>,
    pub(super) name: Option<String>,
    pub(super) children: Vec<Node>,
}

/// Every page, in order.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Tree {
    pub(super) pages: Vec<PageNode>,
    /// The next number for a node with no record.
    pub(super) next_fresh: u32,
}

impl Tree {
    pub(super) fn fresh(&mut self) -> NodeId {
        self.next_fresh += 1;
        NodeId::Fresh(self.next_fresh)
    }
}

// ############
// # Building #
// ############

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
                .map(|slot| node_of(records, launchers, slot, &mut tree))
                .collect();
            tree.pages.push(PageNode {
                id: NodeId::Record(format!("page.{}", page.id)),
                stored: Some(Stored {
                    parent: String::new(),
                    order: page.order,
                    size: TileSize::Medium,
                    name: page.name.clone(),
                    appearance: TileAppearance::default(),
                }),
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
    tree
}

fn node_of(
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
                    parent: format!("page.{}", folder.page),
                    order: folder.order,
                    size: folder.size,
                    name: folder.name.clone(),
                    appearance: TileAppearance::default(),
                }),
                size,
                name: folder.and_then(|folder| folder.name.clone()),
                children,
            })
        }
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
    let size = stored.as_ref().map_or(tile.size, |stored| stored.size);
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
    }
}

/// A tile whose launcher is gone: kept in place, never shown.
fn hidden_node(records: &StartRecords, record: &str) -> TileNode {
    let stored = stored_tile(records, record);
    TileNode {
        id: NodeId::Record(record.to_owned()),
        size: stored
            .as_ref()
            .map_or(TileSize::Medium, |stored| stored.size),
        name: None,
        stored,
        shown_name: String::new(),
        default_name: None,
        target: None,
        target_path: None,
        locked: true,
        hidden: true,
        appearance: TileAppearance::default(),
    }
}

fn stored_tile(records: &StartRecords, record: &str) -> Option<Stored> {
    let id = record.strip_prefix("tile.")?;
    let tile = records.tiles.iter().find(|tile| tile.id == id)?;
    Some(Stored {
        parent: match &tile.parent {
            TileParent::Page(page) => format!("page.{page}"),
            TileParent::Folder(folder) => format!("folder.{folder}"),
        },
        order: tile.order,
        size: tile.size,
        name: tile.label.clone(),
        appearance: tile.appearance.clone(),
    })
}
