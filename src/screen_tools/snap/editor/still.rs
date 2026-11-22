//! Points and rectangles in still pixels: f32, origin at the still's
//! top-left, never referring to the bitmap, so a mark means the same over any
//! still of any size.

/// A point in still pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StillPoint {
    pub x: f32,
    pub y: f32,
}

/// A rectangle in still pixels, `left <= right` and `top <= bottom`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StillRect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl StillPoint {
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

impl StillRect {
    /// The rectangle two opposite corners span, whichever way they were dragged.
    pub fn from_corners(first: StillPoint, second: StillPoint) -> StillRect {
        StillRect {
            left: first.x.min(second.x),
            top: first.y.min(second.y),
            right: first.x.max(second.x),
            bottom: first.y.max(second.y),
        }
    }

    pub fn width(self) -> f32 {
        self.right - self.left
    }

    pub fn height(self) -> f32 {
        self.bottom - self.top
    }

    pub fn contains(self, point: StillPoint) -> bool {
        point.x >= self.left && point.x <= self.right && point.y >= self.top && point.y <= self.bottom
    }

    /// The rectangle grown by `amount` on every side.
    pub fn inflated(self, amount: f32) -> StillRect {
        StillRect { left: self.left - amount, top: self.top - amount, right: self.right + amount, bottom: self.bottom + amount }
    }

    /// Whether the two rectangles share any area or edge.
    pub fn meets(self, other: StillRect) -> bool {
        self.left <= other.right && other.left <= self.right && self.top <= other.bottom && other.top <= self.bottom
    }

    pub fn is_finite(self) -> bool {
        self.left.is_finite() && self.top.is_finite() && self.right.is_finite() && self.bottom.is_finite()
    }

    /// The smallest rectangle holding every point, or `None` with no point.
    pub fn around(points: &[StillPoint]) -> Option<StillRect> {
        let (first, rest) = points.split_first()?;
        let start = StillRect { left: first.x, top: first.y, right: first.x, bottom: first.y };
        Some(rest.iter().fold(start, |whole, point| StillRect {
            left: whole.left.min(point.x),
            top: whole.top.min(point.y),
            right: whole.right.max(point.x),
            bottom: whole.bottom.max(point.y),
        }))
    }
}
