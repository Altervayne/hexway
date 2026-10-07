//! What the application hands Start: the content it shows at each open (the
//! layout, the actions results offer, the quick commands and routines, the
//! band), where it opens, and what the probes found of path tiles.

// -- Crate Imports --
use super::commands::CommandContent;
use crate::config::{BarStyle, DockEdge, StartLayout};
use crate::render::LogicalSize;
use crate::ui::widget::QuickAction;

// ###########
// # Context #
// ###########

/// The short accent line where Start meets a docked bar: the bar's edge and the
/// line's centre along it, in Start-local DIPs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StartSeam {
    pub edge: DockEdge,
    pub center: f32,
}

/// A built-in action Start offers in results.
#[derive(Clone, Debug, PartialEq)]
pub struct StartActionEntry {
    pub label: String,
    pub action: QuickAction,
    /// The inline confirm's question, for an action that cannot be undone.
    pub confirm: Option<String>,
}

/// Whether a path tile's target was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileStatus {
    Missing,
    DriveUnavailable,
}

/// What Start shows, built by the application from the settings.
pub struct StartContent {
    pub layout: StartLayout,
    pub actions: Vec<StartActionEntry>,
    pub style: BarStyle,
    /// Lock Start layout, and whether `config.ini` sets it.
    pub lock_layout: bool,
    pub lock_layout_in_config: bool,
    /// The quick commands, the routines and the band.
    pub commands: CommandContent,
}

/// Where Start opens: its size, the seam toward a docked bar, and the side it
/// sits flush against, whose corners stay square.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StartPlacement {
    pub size: LogicalSize,
    pub seam: Option<StartSeam>,
    pub flush_edge: Option<DockEdge>,
}
