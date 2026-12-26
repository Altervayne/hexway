//! What a ring makes of the pointer besides its aim: the moves the ring itself
//! makes it do, which clicks are the second of a double click, and its place
//! in the session's points.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::platform::PhysicalPoint;
use crate::ring::Point;
use crate::screen_tools::DoubleClick;

pub(super) fn point(pixels: PhysicalPoint) -> Point {
    Point::new(f64::from(pixels.x), f64::from(pixels.y))
}

/// A shift as whole pixels: the session places every centre on one.
pub(super) fn pixels(point: Point) -> PhysicalPoint {
    PhysicalPoint { x: point.x.round() as i32, y: point.y.round() as i32 }
}

/// A pointer moved by the ring itself.
#[derive(Clone, Copy, Debug)]
pub(super) struct PointerJump {
    /// When, on the clock of what is heard.
    pub(super) at: Duration,
    pub(super) from: PhysicalPoint,
    pub(super) shift: PhysicalPoint,
}

impl PointerJump {
    /// Where a pointer seen at `place`, `at` a moment, is once this move is
    /// counted in. The clock ticks slowly, so within the move's own tick the
    /// nearer end of it decides.
    pub(super) fn settle(self, at: Duration, place: PhysicalPoint) -> PhysicalPoint {
        let moved = PhysicalPoint { x: place.x + self.shift.x, y: place.y + self.shift.y };
        let from = point(self.from);
        let to = from + point(self.shift);
        let nearer_from = point(place).distance_to(from) < point(place).distance_to(to);
        if at < self.at || at == self.at && nearer_from { moved } else { place }
    }
}

/// Tells the second click of a double click, by when and where the button went
/// down.
#[derive(Debug)]
pub(super) struct ClickPairs {
    rule: DoubleClick,
    first: Option<FirstPress>,
    /// The press under way is the second of two.
    second: bool,
}

#[derive(Clone, Copy, Debug)]
struct FirstPress {
    at: Duration,
    place: PhysicalPoint,
    /// The same place on the pointer since the ring moved it.
    moved: PhysicalPoint,
}

impl ClickPairs {
    pub(super) fn new(rule: DoubleClick) -> ClickPairs {
        ClickPairs { rule, first: None, second: false }
    }

    /// The main button went down.
    pub(super) fn pressed(&mut self, at: Duration, place: PhysicalPoint) {
        let (across, down) = self.rule.apart;
        let near = |first: PhysicalPoint| (place.x - first.x).abs() <= across / 2 && (place.y - first.y).abs() <= down / 2;
        self.second = self.first.is_some_and(|first| {
            at.saturating_sub(first.at) <= self.rule.within && (near(first.place) || near(first.moved))
        });
        self.first = (!self.second).then_some(FirstPress { at, place, moved: place });
    }

    /// The ring moved the pointer by `shift`.
    pub(super) fn jumped(&mut self, shift: PhysicalPoint) {
        if let Some(first) = &mut self.first {
            first.moved = PhysicalPoint { x: first.moved.x + shift.x, y: first.moved.y + shift.y };
        }
    }

    /// Whether the press under way, or just up, is the second of two.
    pub(super) fn second(&self) -> bool {
        self.second
    }
}
