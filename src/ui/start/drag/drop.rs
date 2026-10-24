//! What a release does, as the drag decides it from where the pointer is.

// -- Crate Imports --
use super::Spot;
use crate::config::{Anchor, Footprint};

/// What a release does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::start) enum DragDrop {
    /// Dropped where it started.
    Nothing,
    /// Outside, off the grid, or back on its own folder: it flies home.
    Cancel,
    /// Where the page has no room for the tiles it would push aside: it flies
    /// home, and Start says why.
    Refused,
    /// To this cell of this page, the tiles it covers pushed aside.
    Place {
        page: usize,
        cell: Anchor,
    },
    /// Released on another page's dot: to that page's first free cell.
    ToPage(usize),
    /// Into the tab `tab` of the panel at this page index: at `cell` of the
    /// tab's grid, the items it covers pushed aside, or at its first free
    /// cell.
    IntoTab {
        panel: usize,
        tab: usize,
        cell: Option<Anchor>,
    },
    /// Into the folder there, at this index among its tiles.
    IntoFolder {
        folder: Spot,
        index: Option<usize>,
    },
    /// Onto the middle of the tile there.
    Merge(Spot),
    Resize(Footprint),
}
