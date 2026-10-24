//! Editing the side panel from Start: its keys, its remove buttons and where
//! the keyboard's focus lands after an edit (`edit`), its menus with edit
//! mode's "+ Add" and its cascades (`menus`), moving its items and icons by
//! dragging them, and pinning one to the grid (`drag`), and copying a tile
//! into it (`seam`). Its layout, drawing and running are `side_panel`,
//! `draw` and `side_runs`.

// Submodules.
mod drag;
mod edit;
mod menus;
mod seam;
#[cfg(test)]
mod seam_tests;
#[cfg(test)]
mod side_tests;

// -- Crate Imports --
use super::{Creation, PathKind};
use crate::config::{Anchor, PanelSide, SideEdit, SideSpot, TileTarget};

pub(super) use drag::{PINNED, SideDrag, SideDrop, SideHold};
pub(super) use edit::SideLanding;
pub(super) use seam::{SideAim, SideCue};

/// What a change to the side panel made in Start asks of the application,
/// each one step of Start's history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SideAction {
    /// Change its items, by the places Start shows.
    Edit(SideEdit),
    /// Run it down this side of Start.
    Put(PanelSide),
    /// Pick a file or folder with the system's Open dialog and put a quick
    /// command opening it at its end.
    Path(PathKind),
    /// Make a new quick command or routine in the editor window, put at its
    /// end once it is written.
    New(Creation),
    /// Pin what its item at `index` runs (its icon `entry`, in an icon row)
    /// as a medium tile on `page`, at `cell` or at the first free one; the
    /// panel keeps its item.
    Pin {
        index: usize,
        entry: Option<usize>,
        page: usize,
        cell: Option<Anchor>,
    },
    /// Copy a tile running `target`, named `name`, into it at `spot`; the
    /// tile stays.
    Copy {
        target: TileTarget,
        name: String,
        spot: SideSpot,
    },
}
