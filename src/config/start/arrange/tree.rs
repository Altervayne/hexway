//! The layout as the edits see it: every page, folder and tile in order,
//! each with the record it comes from and what that record stores, the cell a
//! page's tile or folder sits at, the tiles with no record yet (the seed's, a
//! launcher's no tile names), and the tiles hidden because their launcher is
//! gone, kept in place so renumbering a parent never shifts them. It is built
//! from the same slots and the same cell resolution the shown layout comes
//! from, so a position Start shows is a position here.

// -- Crate Imports --
use super::super::appearance::TileAppearance;
use super::super::default_name::DefaultName;
use super::super::flow::CellPlacement;
use super::super::grid::Anchor;
use super::super::size::TileSize;
use super::super::target::TileTarget;

pub(super) use super::tree_build::build_tree;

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
    /// The cell its record names, `col` then `row`.
    pub(super) cell: Option<Anchor>,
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
    pub(super) size: TileSize,
    pub(super) name: Option<String>,
    pub(super) children: Vec<TileNode>,
    /// Where it sits on its page.
    pub(super) cell: Option<CellPlacement>,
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

    pub(super) fn stored(&self) -> Option<&Stored> {
        match self {
            Node::Tile(tile) => tile.stored.as_ref(),
            Node::Folder(folder) => folder.stored.as_ref(),
        }
    }

    pub(super) fn cell(&self) -> Option<CellPlacement> {
        match self {
            Node::Tile(tile) => tile.cell,
            Node::Folder(folder) => folder.cell,
        }
    }

    pub(super) fn set_cell(&mut self, cell: Option<CellPlacement>) {
        match self {
            Node::Tile(tile) => tile.cell = cell,
            Node::Folder(folder) => folder.cell = cell,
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
}

impl Tree {
    pub(super) fn fresh(&mut self) -> NodeId {
        self.next_fresh += 1;
        NodeId::Fresh(self.next_fresh)
    }
}
