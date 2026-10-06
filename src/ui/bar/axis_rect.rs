//! A rect in the bar's own terms: along the bar from its start (`main`) and
//! across it from the screen edge (`cross`). The layout works only in these,
//! and the edge maps each to a bar-local rect at the end, so a top bar is a
//! bottom bar mirrored and a right bar a left one.

// -- Crate Imports --
use crate::config::DockEdge;
use crate::render::LogicalRect;

/// A rect along the bar (`main`) and across it from the screen edge (`cross`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct AxisRect {
    pub(super) main: f32,
    pub(super) main_length: f32,
    pub(super) cross: f32,
    pub(super) cross_length: f32,
}

impl AxisRect {
    pub(super) fn main_end(&self) -> f32 {
        self.main + self.main_length
    }

    pub(super) fn inset(&self, amount: f32) -> AxisRect {
        AxisRect {
            main: self.main + amount,
            main_length: self.main_length - amount * 2.0,
            cross: self.cross + amount,
            cross_length: self.cross_length - amount * 2.0,
        }
    }

    /// The bar-local rect for an edge, with the screen edge at cross zero.
    pub(super) fn to_rect(self, edge: DockEdge, band: f32) -> LogicalRect {
        let (main_start, main_end) = (self.main, self.main_end());
        let (near, far) = (self.cross, self.cross + self.cross_length);
        match edge {
            DockEdge::Bottom => LogicalRect {
                left: main_start,
                top: band - far,
                right: main_end,
                bottom: band - near,
            },
            DockEdge::Top => LogicalRect {
                left: main_start,
                top: near,
                right: main_end,
                bottom: far,
            },
            DockEdge::Left => LogicalRect {
                left: near,
                top: main_start,
                right: far,
                bottom: main_end,
            },
            DockEdge::Right => LogicalRect {
                left: band - far,
                top: main_start,
                right: band - near,
                bottom: main_end,
            },
        }
    }
}
