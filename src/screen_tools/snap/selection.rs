//! What Hexsnap lights or draws: an area on the desktop, what it holds (a
//! window, an element of one, a drawn area, a screen or every screen), the
//! window traced round a lit element, and the sides of a drawn area that
//! snapped. An area between two corners runs from the smaller to before the
//! larger on each axis, so a press and release on one row take nothing.

// -- Crate Imports --
use super::super::session::frame_set::{VirtualPoint, VirtualRect};
use super::smart_area::{ElementKind, Levels, Outer};
use super::window_snap::SnappedSide;

/// What a selection holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    /// A window, by its place in the window list.
    Window(usize),
    /// The screen under no window.
    Desktop,
    Element(ElementKind),
    /// An area drawn by hand.
    Area,
    /// A screen, by its place among the frames.
    Screen(usize),
    AllScreens,
}

/// What is lit or drawn, in desktop pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    pub area: VirtualRect,
    pub taken: Taken,
    /// The window round a lit element, traced so its level reads at a glance.
    pub trace: Option<VirtualRect>,
    /// The sides of a drawn area that snapped.
    pub snapped: Vec<SnappedSide>,
    /// A lit element whose plate stands under it: the strip above holds
    /// ink, its own label as a rule.
    pub label_above: bool,
}

/// What the levels light at `depth`.
pub(super) fn lit(levels: &Levels, depth: usize) -> Selection {
    let (area, element) = levels.at_depth(depth);
    let taken = match (element, levels.outer) {
        (Some(kind), _) => Taken::Element(kind),
        (None, Outer::Window(place)) => Taken::Window(place),
        (None, Outer::Desktop(_)) => Taken::Desktop,
    };
    Selection { area, taken, trace: element.map(|_| levels.outer_area), snapped: Vec::new(), label_above: false }
}

/// A whole window or screen, lit.
pub(super) fn whole(area: VirtualRect, taken: Taken) -> Selection {
    Selection { area, taken, trace: None, snapped: Vec::new(), label_above: false }
}

/// An area drawn by hand, with the sides that snapped.
pub(super) fn drawn(area: VirtualRect, snapped: Vec<SnappedSide>) -> Selection {
    Selection { area, taken: Taken::Area, trace: None, snapped, label_above: false }
}

/// The area between two corners.
pub(super) fn rect_between(first: VirtualPoint, second: VirtualPoint) -> VirtualRect {
    VirtualRect {
        left: first.x.min(second.x),
        top: first.y.min(second.y),
        right: first.x.max(second.x),
        bottom: first.y.max(second.y),
    }
}

/// Whether `area` holds no pixel.
pub fn is_empty(area: VirtualRect) -> bool {
    area.left >= area.right || area.top >= area.bottom
}

/// The smallest rectangle holding both.
pub(super) fn union(first: VirtualRect, second: VirtualRect) -> VirtualRect {
    VirtualRect {
        left: first.left.min(second.left),
        top: first.top.min(second.top),
        right: first.right.max(second.right),
        bottom: first.bottom.max(second.bottom),
    }
}
