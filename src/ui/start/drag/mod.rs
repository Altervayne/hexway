//! Dragging tiles inside Start, as a pure state machine over the pointer and
//! an injected clock. A press arms on a tile, a folder's tile or a size
//! handle; 8 DIP of movement lifts it; a pen or a finger held still for
//! 600 ms enters edit mode instead, and a slow mouse click is still a click.
//! While lifted, where the pointer is decides what a release does (`aim`):
//! on the grid the tile snaps to the nearest cell and the drop is planned
//! there, the tiles it covers pushed to their nearest free cells, or refused
//! when one has nowhere to go; a tile's middle half merges instead, in and
//! out of edit mode. Over a tab panel's well the drop is planned on the shown
//! tab's own grid (`aim_tabs`), and a hold on a tab's pill shows that tab.
//! Dwells (a folder's merge, its spring-open, a page flip at the edge or on
//! a page dot, a pill) measure stillness against deadlines the caller wakes
//! Start for. Every way a drag ends other than a drop on a grid sends the
//! tile home, and nothing but an explicit unpin ever removes one.

// Submodules.
mod aim;
mod aim_folder;
mod aim_tabs;
mod cue;
mod drop;
mod frame;
#[cfg(test)]
pub(super) mod drag_harness;
#[cfg(test)]
mod drag_rules_tests;
#[cfg(test)]
mod drag_tests;
#[cfg(test)]
mod folder_aim_tests;
#[cfg(test)]
mod grid_drag_tests;
mod session;
mod session_release;

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::config::{Anchor, CellPlacement, FootprintBounds, ItemAddress, TileSize};
use crate::render::{LogicalPoint, LogicalRect};

pub(super) use cue::MergeCue;
pub(super) use frame::{DragFrame, FolderFrame, PanelFrame, Spot};
pub(super) use drop::DragDrop;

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
/// Stillness on a page dot before the page shows, and on a tab's pill before
/// the tab shows.
pub(super) const DOT_DWELL: Duration = Duration::from_millis(400);
/// How far beside Start the edge zones reach.
pub(super) const EDGE_ZONE: f32 = 24.0;
/// Movement that still counts as still.
const STILL_DISTANCE: f32 = 4.0;
/// The flight home after a cancel.
pub(super) const FLIGHT: Duration = Duration::from_millis(150);
/// Stillness over a merge target before the lifted tile shrinks to its half
/// size, so a tile carried across others keeps its size.
pub(super) const SETTLE: Duration = Duration::from_millis(135);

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
    /// A tile's size handle, or a panel's grip, in edit mode.
    Handle(usize),
    /// An item of the tab a panel shows, by the panel's index and its place,
    /// and its size handle in edit mode.
    Inner(usize, usize),
    InnerHandle(usize, usize),
    /// A tab's pill, by the panel's index and the tab's place: a drag along
    /// the strip moves the tab.
    Pill(usize, usize),
    /// A side panel item in edit mode, or one of an icon row's icons.
    Side(usize, Option<usize>),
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
    /// Over the header, the page bar or a page dot: the ghost hides.
    OffGrid,
    Outside,
    /// Inside the open folder.
    Folder,
    /// On the pill of tab `tab` of the panel at `panel`: a release puts the
    /// item in that tab's first free cell.
    Pill {
        panel: usize,
        tab: usize,
    },
}

/// A dwell under way, keyed by its zone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum DwellZone {
    Dot(usize),
    LeftEdge,
    RightEdge {
        new_page: bool,
    },
    /// The middle of a tile, on the page or in a tab.
    Merge(Spot),
    /// The pill of tab `tab` of the panel at `panel` on the page.
    Pill {
        panel: usize,
        tab: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Dwell {
    pub(super) zone: DwellZone,
    pub(super) started: Instant,
    pub(super) length: Duration,
    /// Where a stillness dwell began: moving 4 DIP from it starts it again.
    pub(super) anchor: Option<LogicalPoint>,
}

/// Where a drop lands: the lifted tile's anchor, and each other item by its
/// index at its cell once the tiles the drop covers are pushed aside, or
/// none when one of them has nowhere to go; on the page, or in the tab a
/// panel shows, by the panel's index and the tab's.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct DropPlan {
    pub(super) anchor: Anchor,
    pub(super) cells: Option<Vec<(usize, CellPlacement)>>,
    pub(super) tab: Option<(usize, usize)>,
}

impl DropPlan {
    /// Whether the page has room for the drop.
    pub(super) fn fits(&self) -> bool {
        self.cells.is_some()
    }
}

/// What a page flip a dwell fired asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DragEffect {
    /// Show `page`; the drop is planned again on it.
    GoToPage(usize),
    /// Add an empty page after the last, then show it.
    AddPage,
    /// Open the folder there, to place the tile precisely.
    OpenFolder(Spot),
    /// The pointer left the open folder's panel.
    CloseFolder,
    /// The drop's plan moved: the tiles it pushes slide to their cells.
    Reflowed,
    /// Show tab `tab` of the panel at `panel` on the page.
    ShowTab {
        panel: usize,
        tab: usize,
    },
}

/// A lifted tile.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct DragSession {
    pub(super) source: DragSource,
    /// Whether the lifted item is a group, a label or a panel, which never
    /// merges.
    pub(super) never_merges: bool,
    /// Whether the lifted item is a panel, which never goes into a tab.
    pub(super) panel: bool,
    /// A group's or a label's footprint bounds: its size handle moves a cell
    /// at a time within them. `None` for a tile, which keeps its four sizes.
    pub(super) freeform: Option<FootprintBounds>,
    /// Where the pointer last came to rest, and since when: a move of more
    /// than 4 DIP starts it again.
    pub(super) settle: (LogicalPoint, Instant),
    /// The pointer has rested there long enough for the lifted tile over a
    /// merge target to shrink.
    pub(super) settled: bool,
    /// The item where it started.
    pub(super) item: ItemAddress,
    /// The size its face draws at, and the cells it takes: a group's own
    /// footprint, which no size may have.
    pub(super) size: TileSize,
    pub(super) footprint: (u32, u32),
    /// Its box when it lifted, in Start's DIPs.
    pub(super) origin: LogicalRect,
    /// Where the pointer holds it, from its top-left.
    pub(super) grab: LogicalPoint,
    pub(super) pointer: LogicalPoint,
    /// Where a drop on the page lands now, while the pointer is over the
    /// grid and not merging.
    pub(super) plan: Option<DropPlan>,
    pub(super) target: DragTarget,
    pub(super) dwell: Option<Dwell>,
    /// The tile a release merges with, and the page it and its hold were
    /// aimed on.
    pub(super) merge: Option<Spot>,
    pub(super) merge_page: usize,
    /// When the folder being merged with springs open.
    pub(super) spring_at: Option<(Instant, Spot)>,
    pub(super) folder_insert: usize,
    /// The tile under the pointer.
    pub(super) over_tile: Option<Spot>,
    /// The drag added an empty page after the last one.
    pub(super) added_page: bool,
    /// The panel a hold on a pill switched, by its record, and the tab it
    /// showed before: a cancel shows it again.
    pub(super) switched_from: Option<(String, usize)>,
    /// The pill whose hold is done, by its panel's index and its tab's, while
    /// the pointer stays on it: its trace stays closed.
    pub(super) held_pill: Option<(usize, usize)>,
}
