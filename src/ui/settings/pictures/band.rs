//! A bar in a picture by its own two directions: along the screen's edge it
//! stands on, and up from that edge, so one drawing serves all four.

// -- Crate Imports --
use super::parts::Look;
use super::sketch::Area;
use crate::config::DockEdge;

/// The edge a picture's bar stands on.
#[derive(Clone, Copy)]
pub(super) struct Band {
    edge: DockEdge,
    size: (f32, f32),
}

impl Band {
    /// The band of `look`'s bar in a picture of `size`.
    pub(super) fn of(look: &Look, size: (f32, f32)) -> Band {
        Band { edge: look.edge(), size }
    }

    pub(super) fn is_side(self) -> bool {
        !self.edge.is_horizontal()
    }

    /// The edge's length.
    pub(super) fn length(self) -> f32 {
        if self.is_side() { self.size.1 } else { self.size.0 }
    }

    /// The box from `along` the edge and `up` from it, `long` by `thick`.
    pub(super) fn area(self, (along, up): (f32, f32), (long, thick): (f32, f32)) -> Area {
        match self.edge {
            DockEdge::Bottom => (along, self.size.1 - up - thick, long, thick),
            DockEdge::Top => (along, up, long, thick),
            DockEdge::Left => (up, along, thick, long),
            DockEdge::Right => (self.size.0 - up - thick, along, thick, long),
        }
    }

    /// The point `along` the edge and `up` from it.
    pub(super) fn at(self, along: f32, up: f32) -> (f32, f32) {
        let (x, y, ..) = self.area((along, up), (0.0, 0.0));
        (x, y)
    }

    /// The box of a surface `thick` along the whole edge, its ends and its
    /// outer side out of the picture.
    pub(super) fn whole(self, thick: f32) -> Area {
        self.area((-2.0, -3.0), (self.length() + 4.0, thick + 3.0))
    }

    /// What `margin` round it and a bar `thick` leave of the picture.
    pub(super) fn beside(self, thick: f32, (margin, gap): (f32, f32)) -> Area {
        let (width, height) = self.size;
        let (wide, high) = (width - 2.0 * margin, height - 2.0 * margin);
        let taken = thick + gap - margin;
        match self.edge {
            DockEdge::Bottom => (margin, margin, wide, high - taken),
            DockEdge::Top => (margin, thick + gap, wide, high - taken),
            DockEdge::Left => (thick + gap, margin, wide - taken, high),
            DockEdge::Right => (margin, margin, wide - taken, high),
        }
    }
}
