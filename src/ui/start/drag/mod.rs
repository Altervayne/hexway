//! Dragging tiles inside Start, as a pure state machine over the pointer and
//! an injected clock. A press arms on a tile, a folder's tile or a size
//! handle; 8 DIP of movement lifts it; a pen or a finger held still for
//! 600 ms enters edit mode instead, and a slow mouse click is still a click.
//! While lifted, where the pointer is decides what a release does (`aim`):
//! only a tile's outer quarters insert and its middle half merges, an
//! insertion waits for 150 ms of stillness, and for 400 ms after a reflow
//! targets are hit against the places the eye was following. Dwells (a
//! folder's merge, its spring-open, a page flip at the edge or on a page dot)
//! measure stillness against deadlines the caller wakes Start for. Every way a
//! drag ends other than a drop on the grid sends the tile home, and nothing
//! but an explicit unpin ever removes one.

// Submodules.
mod aim;
#[cfg(test)]
pub(super) mod drag_harness;
#[cfg(test)]
mod drag_rules_tests;
#[cfg(test)]
mod drag_tests;
mod session;

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::config::{ItemAddress, StartItem, TileSize};
use crate::render::{LogicalPoint, LogicalRect, LogicalSize};

pub(in crate::ui::start) use aim::on_grid;
pub(super) use session::DragDrop;

/// Movement that lifts a pressed tile.
pub(super) const LIFT_DISTANCE: f32 = 8.0;
/// A pen or finger held this long without moving enters edit mode.
pub(super) const HOLD: Duration = Duration::from_millis(600);
/// Stillness over a tile's middle before it merges.
const FOLDER_DWELL: Duration = Duration::from_millis(500);
/// Stillness over a folder before it springs open, counted from the start.
const SPRING_OPEN: Duration = Duration::from_millis(700);
/// Stillness in an edge zone before the page flips.
const EDGE_DWELL: Duration = Duration::from_millis(600);
/// Stillness on a page dot before the page shows.
const DOT_DWELL: Duration = Duration::from_millis(400);
/// How far beside Start the edge zones reach.
pub(super) const EDGE_ZONE: f32 = 24.0;
/// Stillness before an insertion reflows the page.
const SETTLE: Duration = Duration::from_millis(150);
/// How long targets hit against the places before a reflow.
const AIM_MEMORY: Duration = Duration::from_millis(400);
/// Movement that still counts as still.
const STILL_DISTANCE: f32 = 4.0;
/// The flight home after a cancel.
pub(super) const FLIGHT: Duration = Duration::from_millis(150);

// #########
// # Press #
// #########

/// What a press armed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PressTarget {
    /// A tile or folder on the page, by its index.
    Tile(usize),
    /// A tile in the open folder, by its index there.
    FolderItem(usize),
    /// A tile's size handle, in edit mode.
    Handle(usize),
}

/// A primary press that may become a click, a drag, or a hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Press {
    pub(super) target: PressTarget,
    pub(super) start: LogicalPoint,
    pub(super) at: Instant,
    pub(super) touch: bool,
    pub(super) shift: bool,
    pub(super) control: bool,
    /// It moved past the lift distance.
    pub(super) moved: bool,
    /// A touch hold already entered edit mode.
    pub(super) held: bool,
}

impl Press {
    /// When a touch hold enters edit mode, while one still can.
    pub(super) fn hold_deadline(&self) -> Option<Instant> {
        (self.touch && !self.moved && !self.held).then_some(self.at + HOLD)
    }
}

// ##########
// # Frame #
// ##########

/// The open folder's panel, as a drag aims into it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FolderFrame {
    /// The folder's index on the page.
    pub(super) index: usize,
    pub(super) panel: LogicalRect,
    /// Where the panel's first row of tiles starts, below its top.
    pub(super) body_top: f32,
    pub(super) scroll: f32,
    /// How many tiles the folder shows.
    pub(super) count: usize,
    /// The folder's tile and the way between it and the panel: the pointer
    /// crosses it right after the folder springs open, and the panel stays.
    pub(super) approach: LogicalRect,
}

/// What the page a drag aims over looks like now, in Start's DIPs.
#[derive(Clone, Debug)]
pub(super) struct DragFrame<'a> {
    pub(super) size: LogicalSize,
    /// The grid's area: its cells start at its top-left.
    pub(super) body: LogicalRect,
    /// The current page's items.
    pub(super) items: &'a [StartItem],
    pub(super) page: usize,
    pub(super) page_count: usize,
    pub(super) edit: bool,
    /// The page dots and tabs as last drawn.
    pub(super) dots: Vec<(LogicalRect, usize)>,
    pub(super) folder: Option<FolderFrame>,
}

// ###########
// # Session #
// ###########

/// Where a lifted tile came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DragSource {
    Page,
    Folder,
    /// A size handle: the tile itself changes size.
    Resize,
}

/// What a release does where the pointer is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DragTarget {
    Page,
    /// Over the header, band, footer or a page dot: the ghost hides.
    OffGrid,
    Outside,
    /// Inside the open folder.
    Folder,
}

/// A dwell under way, keyed by its zone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum DwellZone {
    Dot(usize),
    LeftEdge,
    RightEdge {
        new_page: bool,
    },
    /// The middle of the tile at this index on the page.
    Merge(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Dwell {
    pub(super) zone: DwellZone,
    pub(super) started: Instant,
    pub(super) length: Duration,
    /// Where a stillness dwell began: moving 4 DIP from it starts it again.
    pub(super) anchor: Option<LogicalPoint>,
}

/// An insertion waiting for the pointer to rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pending {
    pub(super) index: usize,
    pub(super) point: LogicalPoint,
    pub(super) since: Instant,
}

/// A slot of the page as a drag sees it: an item by its page index, or the
/// ghost (`None`), its box relative to the grid's top-left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct AimSlot {
    pub(super) item: Option<usize>,
    pub(super) rect: LogicalRect,
    pub(super) overflows: bool,
}

/// What a page flip a dwell fired asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DragEffect {
    /// Show `page`; the insertion goes to its end, or to its start.
    GoToPage { page: usize, at_end: bool },
    /// Add an empty page after the last, then show it.
    AddPage,
    /// Open the folder at this page index, to place the tile precisely.
    OpenFolder(usize),
    /// The pointer left the open folder's panel.
    CloseFolder,
    /// The insertion moved: the page reflows.
    Reflowed,
    /// The places before the last reflow stopped counting: the merge ring and
    /// the dwells follow what is under the pointer now, and the insertion
    /// waits for the pointer to move.
    MemoryExpired,
}

/// A lifted tile.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct DragSession {
    pub(super) source: DragSource,
    /// Whether the lifted item is a folder, which never merges.
    pub(super) is_folder: bool,
    /// The item where it started.
    pub(super) item: ItemAddress,
    pub(super) size: TileSize,
    /// Its box when it lifted, in Start's DIPs.
    pub(super) origin: LogicalRect,
    /// Where the pointer holds it, from its top-left.
    pub(super) grab: LogicalPoint,
    pub(super) pointer: LogicalPoint,
    pub(super) insert_index: usize,
    pub(super) target: DragTarget,
    pub(super) dwell: Option<Dwell>,
    /// The page index of the tile a release merges with.
    pub(super) merge: Option<usize>,
    /// When the folder being merged with springs open.
    pub(super) spring_at: Option<(Instant, usize)>,
    pub(super) pending: Option<Pending>,
    /// The slots before the last reflow, and until when they count.
    pub(super) aim: Option<(Vec<AimSlot>, Instant)>,
    pub(super) folder_insert: usize,
    /// The page index of the tile under the pointer.
    pub(super) over_tile: Option<usize>,
    /// The drag added an empty page after the last one.
    pub(super) added_page: bool,
}
