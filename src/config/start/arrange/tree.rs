//! The layout as the edits see it: every page, folder, label, tab panel, tab
//! and tile in order, each with the record it comes from and what that record
//! stores, the cell an item sits at on its page or tab, what has no record
//! yet (the seed's tiles, a launcher's no tile names, the tab a panel with
//! none shows), and the tiles hidden because their launcher is gone, kept in
//! place so renumbering a parent never shifts them. It is built
//! from the same slots and the same cell resolution the shown layout comes
//! from, so a position Start shows is a position here.

// -- Crate Imports --
use super::super::appearance::TileAppearance;
use super::super::default_name::DefaultName;
use super::super::flow::CellPlacement;
use super::super::footprint::Footprint;
use super::super::grid::{Anchor, GridBounds};
use super::super::label::LabelAlign;
use super::super::size::TileSize;
use super::super::target::TileTarget;

pub(super) use super::holders::{Holder, holders};
pub(super) use super::tree_build::build_tree;
pub(super) use super::tree_pages::fit_tree;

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
    /// `page.<id>`, `tab.<id>`, `folder.<id>` or `container.<id>`, lower
    /// case; empty for a page.
    pub(super) parent: String,
    pub(super) order: Option<u32>,
    /// The footprint it reads as, clamped as it was read.
    pub(super) size: Footprint,
    /// The record's own `label`, `name` or `text`.
    pub(super) name: Option<String>,
    /// A tile record's look; the default for anything else.
    pub(super) appearance: TileAppearance,
    /// A label record's alignment; the default for anything else.
    pub(super) align: LabelAlign,
    /// The cell its record names, `col` then `row`.
    pub(super) cell: Option<Anchor>,
}

impl Stored {
    /// What a record of a page, a group or a label stores beyond its place.
    pub(super) fn placed(parent: String, order: Option<u32>, size: Footprint, name: Option<String>) -> Stored {
        Stored {
            parent,
            order,
            size,
            name,
            appearance: TileAppearance::default(),
            align: LabelAlign::default(),
            cell: None,
        }
    }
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
    /// Where it sits on its page; none in a folder or while hidden.
    pub(super) cell: Option<CellPlacement>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct FolderNode {
    pub(super) id: NodeId,
    pub(super) stored: Option<Stored>,
    pub(super) size: Footprint,
    pub(super) name: Option<String>,
    pub(super) children: Vec<TileNode>,
    /// Where it sits on its page.
    pub(super) cell: Option<CellPlacement>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct LabelNode {
    pub(super) id: NodeId,
    pub(super) stored: Option<Stored>,
    pub(super) size: Footprint,
    /// Its text; none for a divider.
    pub(super) text: Option<String>,
    pub(super) align: LabelAlign,
    /// Where it sits on its page.
    pub(super) cell: Option<CellPlacement>,
}

/// A tab panel: its tabs, each with its own children on the tab's grid.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct PanelNode {
    pub(super) id: NodeId,
    pub(super) stored: Option<Stored>,
    pub(super) size: Footprint,
    /// Every tab, in order; there is always at least one.
    pub(super) tabs: Vec<TabNode>,
    /// Where it sits on its page.
    pub(super) cell: Option<CellPlacement>,
}

/// One tab of a panel: its name (none for one Hexway names by its place)
/// and its children, each at its cell on the tab's grid.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct TabNode {
    pub(super) id: NodeId,
    pub(super) stored: Option<Stored>,
    pub(super) name: Option<String>,
    pub(super) children: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Node {
    Tile(TileNode),
    Folder(FolderNode),
    Label(LabelNode),
    Panel(PanelNode),
}

impl Node {
    pub(super) fn id(&self) -> &NodeId {
        match self {
            Node::Tile(tile) => &tile.id,
            Node::Folder(folder) => &folder.id,
            Node::Label(label) => &label.id,
            Node::Panel(panel) => &panel.id,
        }
    }

    /// The cells it takes on its page or tab.
    pub(super) fn footprint(&self) -> Footprint {
        match self {
            Node::Tile(tile) => tile.size.footprint(),
            Node::Folder(folder) => folder.size,
            Node::Label(label) => label.size,
            Node::Panel(panel) => panel.size,
        }
    }

    pub(super) fn is_hidden(&self) -> bool {
        matches!(self, Node::Tile(tile) if tile.hidden)
    }

    pub(super) fn stored(&self) -> Option<&Stored> {
        match self {
            Node::Tile(tile) => tile.stored.as_ref(),
            Node::Folder(folder) => folder.stored.as_ref(),
            Node::Label(label) => label.stored.as_ref(),
            Node::Panel(panel) => panel.stored.as_ref(),
        }
    }

    pub(super) fn cell(&self) -> Option<CellPlacement> {
        match self {
            Node::Tile(tile) => tile.cell,
            Node::Folder(folder) => folder.cell,
            Node::Label(label) => label.cell,
            Node::Panel(panel) => panel.cell,
        }
    }

    pub(super) fn set_cell(&mut self, cell: Option<CellPlacement>) {
        match self {
            Node::Tile(tile) => tile.cell = cell,
            Node::Folder(folder) => folder.cell = cell,
            Node::Label(label) => label.cell = cell,
            Node::Panel(panel) => panel.cell = cell,
        }
    }

    /// The tiles it holds on its own: itself, or a group's, hidden ones
    /// included; none for a label or a panel.
    pub(super) fn tiles(&self) -> &[TileNode] {
        match self {
            Node::Tile(tile) => std::slice::from_ref(tile),
            Node::Folder(folder) => &folder.children,
            Node::Label(_) | Node::Panel(_) => &[],
        }
    }

    /// A panel's tabs; none for anything else.
    pub(super) fn tabs(&self) -> &[TabNode] {
        match self {
            Node::Panel(panel) => &panel.tabs,
            _ => &[],
        }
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
    /// A page's grid as the screen shows it: what an edit places within.
    pub(super) page_bounds: GridBounds,
    /// The items the screen shows away from home, which keep it until an
    /// edit moves them (`fit_tree`), each with its cell at home as the stored
    /// grid resolves it.
    pub(super) fitted: Vec<(NodeId, CellPlacement)>,
    /// The cells a page keeps for such an item whose home starts in a row
    /// the screen shows: that item, its home page, and the part of its cell
    /// the screen shows there, which no other item takes.
    pub(super) reserved: Vec<(NodeId, NodeId, CellPlacement)>,
}

impl Tree {
    pub(super) fn fresh(&mut self) -> NodeId {
        self.next_fresh += 1;
        NodeId::Fresh(self.next_fresh)
    }
}
