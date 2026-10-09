//! The window list on the bar: the slots the application hands it (one per
//! app, or per window), each drawn as a button in the run the fixed modules
//! leave between the Start zone and the End zone. The list never moves a fixed
//! module: it fits its run, shrinking labels, then dropping to icons, then
//! folding the last slots into an overflow tile. While the pointer is over the
//! list nothing reflows: a closed window's button stays as an inert
//! placeholder and a new one waits until the pointer leaves. On a Wide bar an
//! app's row may open onto a row per window and a "New window" row.

// Submodules.
mod button;
mod fit;
mod freeze;
mod icon_box;
mod marks;
mod placement;
mod tree;

// -- Crate Imports --
use crate::config::WindowButtons;
use crate::ui::bar::hives::HiveFace;
use crate::ui::start::IconOf;

pub(super) use button::{ButtonContent, draw_window_button};
pub(super) use fit::FitMode;
pub(super) use freeze::WindowListState;
pub(super) use marks::{active_line_rect, icon_rect, pip_rect, segment_rects};
pub(super) use placement::WindowListInput;

/// The key of the overflow tile, which no slot ever has.
pub(super) const OVERFLOW_KEY: u64 = u64::MAX;

// ########
// # Slot #
// ########

/// One button's worth, as the application describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowSlot {
    /// Stable for as long as the slot lives: hover, press and every layer
    /// follow it, never its position.
    pub key: u64,
    /// The app's icon, drawn one pixel to one pixel once the device holds it.
    pub icon: Option<IconOf>,
    /// What shows until the icon arrives.
    pub initial: char,
    /// The title a labelled button and a row show.
    pub label: String,
    /// How many windows the slot holds; zero for a pinned app not running.
    pub windows: usize,
    /// It holds the active window.
    pub active: bool,
    /// A window of it asked for attention.
    pub attention: bool,
    /// Its window is not responding.
    pub hung: bool,
    /// A launch from it is in flight.
    pub starting: bool,
    /// The rows under it on a Wide bar, when its windows show: one per
    /// window, then "New window".
    pub children: Vec<WindowChild>,
    /// What a hive's button shows; `None` for an app or a window.
    pub hive: Option<HiveFace>,
    /// The colour of a hive one of its windows belongs to: its button wears
    /// that hive's tab.
    pub hive_tab: Option<String>,
    /// One of Hexway's own windows: the mark stands in for its icon.
    pub own: bool,
}

/// A row under an app's row on a Wide bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowChild {
    /// Stable while the row lives, and never a slot's key.
    pub key: u64,
    /// The window it stands for, by its handle bits; `None` for "New window".
    pub window: Option<isize>,
    pub title: String,
    pub active: bool,
}

/// Everything the bar shows of the window list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowListView {
    pub slots: Vec<WindowSlot>,
    pub buttons: Option<WindowButtons>,
}

impl WindowListView {
    /// How buttons show on a bar of this kind: a vertical bar never shows
    /// labels.
    pub(super) fn fit_mode(&self, horizontal: bool) -> FitMode {
        match (self.buttons, horizontal) {
            (_, false) | (None | Some(WindowButtons::Icons), true) => FitMode::Icons,
            (Some(WindowButtons::Labels), true) => FitMode::Labels,
            (Some(WindowButtons::Adaptive), true) => FitMode::Adaptive,
        }
    }
}
