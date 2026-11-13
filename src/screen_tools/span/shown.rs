//! What Hexspan shows of a measurement: Spacing's runs through the pointer,
//! a line or a box, the screen it is on with that screen's DPI, and the
//! edges a line's ends snapped to, each with its length along the screen.

// -- Crate Imports --
use super::super::session::frame_set::{Frame, VirtualPoint, VirtualRect};
use super::super::edges::{Axis, Run, edge_run};
use super::measure::{BoxMeasure, LineMeasure, Reading, Side, SnappedPoint, Spacing};

/// A measurement as it is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Measured {
    /// The runs of like pixels through `at`.
    Spacing { spacing: Spacing, at: VirtualPoint },
    Line(LineMeasure),
    Box(BoxMeasure),
}

impl Measured {
    pub fn reading(self) -> Reading {
        match self {
            Measured::Spacing { spacing, .. } => spacing.reading(),
            Measured::Line(line) => line.reading(),
            Measured::Box(area) => area.reading(),
        }
    }

    /// The pixels it spans across and down, ends included.
    pub fn extent(self) -> (u32, u32) {
        match (self, self.reading()) {
            (Measured::Line(line), _) => line.spans(),
            (_, Reading::Size { width, height }) => (width, height),
            (_, Reading::Length { .. }) => (0, 0),
        }
    }
}

/// An edge a line's end snapped to, drawn for as long as the snap holds:
/// `Horizontal` for an edge between two columns, `outside` the line of
/// pixels just past it, and the run along it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnappedEdge {
    pub axis: Axis,
    pub outside: i32,
    pub run: Run,
}

/// The measurement on show, the screen it is on, and that screen's DPI.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub measured: Measured,
    pub screen: VirtualRect,
    pub dpi: u32,
    pub edges: Vec<SnappedEdge>,
}

/// The edges `end` snapped to, each with its run along the screen.
pub(super) fn edges_of<Pixels: AsRef<[u8]>>(frame: &Frame<Pixels>, end: SnappedPoint) -> impl Iterator<Item = SnappedEdge> {
    let step = |side: Side| match side {
        Side::Start => -1,
        Side::End => 1,
    };
    let point = end.point;
    let across = end.snapped_x.map(|side| {
        let outside = point.x + step(side);
        let run = edge_run(frame, Axis::Horizontal, point.x, outside, point.y);
        SnappedEdge { axis: Axis::Horizontal, outside, run }
    });
    let down = end.snapped_y.map(|side| {
        let outside = point.y + step(side);
        let run = edge_run(frame, Axis::Vertical, point.y, outside, point.x);
        SnappedEdge { axis: Axis::Vertical, outside, run }
    });
    across.into_iter().chain(down)
}
