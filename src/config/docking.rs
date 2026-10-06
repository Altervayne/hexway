//! `DockEdge`: the screen edge a bar docks against. Pure data, shared by the
//! resolver, the app's placement, and the platform appbar.

// #############
// # Dock edge #
// #############

/// The screen edge a bar docks against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockEdge {
    Top,
    Bottom,
    Left,
    Right,
}

impl DockEdge {
    /// The edge a bar docks to unless its monitor section says otherwise. Named
    /// rather than hardcoded at the use site so no code assumes a constant
    /// edge.
    pub const DEFAULT: DockEdge = DockEdge::Bottom;

    /// Whether a bar on this edge runs along the top or bottom of its screen.
    pub fn is_horizontal(self) -> bool {
        matches!(self, DockEdge::Top | DockEdge::Bottom)
    }
}
