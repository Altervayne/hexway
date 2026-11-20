//! One mark on a still: what it is, where it lies and in which ink. Geometry
//! is in still pixels (f32, origin at the still's top-left) and never refers
//! to the bitmap, so a mark means the same over any still of any size. A mark
//! is never changed once made: an edit builds a new one, and a document shares
//! the old ones between its states.

// -- Crate Imports --
use crate::screen_tools::session::frame_set::Pixel;

// ##########
// # Points #
// ##########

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

// #########
// # Marks #
// #########

/// A mark's identity, kept across every edit of it and never reused in a
/// document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MarkId(pub u32);

/// The stretch of a recording a mark shows in, in milliseconds. A still's
/// marks have none: they show throughout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeSpan {
    pub start_ms: u64,
    pub end_ms: u64,
}

/// What a mark is and its geometry.
#[derive(Clone, Debug, PartialEq)]
pub enum MarkKind {
    /// A freehand stroke, its points already simplified.
    Pen { points: Vec<StillPoint> },
    /// A wide translucent stroke.
    Highlighter { points: Vec<StillPoint> },
    /// A shaft from `from` to `to`, with a head at `to` unless it is a plain line.
    Arrow { from: StillPoint, to: StillPoint, line: bool },
    /// A rectangle outline, its outer edge on `bounds`.
    Rectangle { bounds: StillRect },
    /// An ellipse outline inside `bounds`.
    Ellipse { bounds: StillRect },
    /// Text in a box; the mark's width is the text size.
    Text { bounds: StillRect, text: String, plate: bool },
    /// A numbered badge about `centre`; its number comes from its place in
    /// the document's order, and the mark's width is the badge radius.
    Step { centre: StillPoint },
    /// An opaque block over `bounds`.
    Solid { bounds: StillRect },
    /// The base still pixelated in blocks of `block` pixels over `bounds`.
    Mosaic { bounds: StillRect, block: u32 },
}

/// The name of a kind, for what says which mark an edit made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkTag {
    Pen,
    Highlighter,
    Arrow,
    Rectangle,
    Ellipse,
    Text,
    Step,
    Solid,
    Mosaic,
}

/// The triangle of an arrow's head: the tip, then the two wings. The head is
/// `3w + 8` long and `2.5w + 6` across for a shaft of width `w`.
pub fn arrow_head(from: StillPoint, to: StillPoint, width: f32) -> Option<[StillPoint; 3]> {
    let (run_x, run_y) = (to.x - from.x, to.y - from.y);
    let length = run_x.hypot(run_y);
    if length <= 0.0 || !length.is_finite() {
        return None;
    }
    let (along_x, along_y) = (run_x / length, run_y / length);
    let depth = 3.0 * width + 8.0;
    let (base_x, base_y) = (to.x - along_x * depth, to.y - along_y * depth);
    let (side_x, side_y) = (-along_y * (2.5 * width + 6.0) / 2.0, along_x * (2.5 * width + 6.0) / 2.0);
    Some([to, StillPoint { x: base_x + side_x, y: base_y + side_y }, StillPoint { x: base_x - side_x, y: base_y - side_y }])
}

/// A mark: its kind, ink and stroke width, in still pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub id: MarkId,
    pub kind: MarkKind,
    pub ink: Pixel,
    pub width: f32,
    pub span: Option<TimeSpan>,
}

impl Mark {
    pub fn new(id: MarkId, kind: MarkKind, ink: Pixel, width: f32) -> Mark {
        Mark { id, kind, ink, width, span: None }
    }

    pub fn is_step(&self) -> bool {
        matches!(self.kind, MarkKind::Step { .. })
    }

    /// The rectangle the geometry spans, without the stroke's own thickness.
    pub fn frame(&self) -> StillRect {
        match &self.kind {
            MarkKind::Pen { points } | MarkKind::Highlighter { points } => StillRect::around(points).unwrap_or(EMPTY),
            MarkKind::Arrow { from, to, .. } => StillRect::from_corners(*from, *to),
            MarkKind::Rectangle { bounds }
            | MarkKind::Ellipse { bounds }
            | MarkKind::Text { bounds, .. }
            | MarkKind::Solid { bounds }
            | MarkKind::Mosaic { bounds, .. } => *bounds,
            MarkKind::Step { centre } => StillRect::from_corners(*centre, *centre),
        }
    }

    /// The rectangle everything of the mark lies in, the stroke and an
    /// arrow's head included. A rectangle's and an ellipse's strokes are drawn
    /// inward, their outer edge on the frame.
    pub fn bounds(&self) -> StillRect {
        match &self.kind {
            MarkKind::Step { .. } => self.frame().inflated(self.width),
            MarkKind::Solid { .. }
            | MarkKind::Mosaic { .. }
            | MarkKind::Text { .. }
            | MarkKind::Rectangle { .. }
            | MarkKind::Ellipse { .. } => self.frame(),
            MarkKind::Arrow { .. } => {
                let shaft = self.frame().inflated(self.width / 2.0);
                let mut corners = vec![StillPoint { x: shaft.left, y: shaft.top }, StillPoint { x: shaft.right, y: shaft.bottom }];
                corners.extend(self.head().into_iter().flatten());
                StillRect::around(&corners).unwrap_or(shaft)
            }
            _ => self.frame().inflated(self.width / 2.0),
        }
    }

    /// The head's triangle of an arrow that has one.
    pub fn head(&self) -> Option<[StillPoint; 3]> {
        match self.kind {
            MarkKind::Arrow { from, to, line: false } => arrow_head(from, to, self.width),
            _ => None,
        }
    }

    pub fn tag(&self) -> MarkTag {
        match self.kind {
            MarkKind::Pen { .. } => MarkTag::Pen,
            MarkKind::Highlighter { .. } => MarkTag::Highlighter,
            MarkKind::Arrow { .. } => MarkTag::Arrow,
            MarkKind::Rectangle { .. } => MarkTag::Rectangle,
            MarkKind::Ellipse { .. } => MarkTag::Ellipse,
            MarkKind::Text { .. } => MarkTag::Text,
            MarkKind::Step { .. } => MarkTag::Step,
            MarkKind::Solid { .. } => MarkTag::Solid,
            MarkKind::Mosaic { .. } => MarkTag::Mosaic,
        }
    }

    /// Whether every coordinate and the width are real numbers.
    pub fn is_finite(&self) -> bool {
        self.width.is_finite()
            && match &self.kind {
                MarkKind::Pen { points } | MarkKind::Highlighter { points } => points.iter().all(|point| point.is_finite()),
                MarkKind::Arrow { from, to, .. } => from.is_finite() && to.is_finite(),
                MarkKind::Step { centre } => centre.is_finite(),
                MarkKind::Rectangle { bounds }
                | MarkKind::Ellipse { bounds }
                | MarkKind::Text { bounds, .. }
                | MarkKind::Solid { bounds }
                | MarkKind::Mosaic { bounds, .. } => bounds.is_finite(),
            }
    }

    /// The same mark with every point sent through `map`.
    fn mapped(&self, map: impl Fn(StillPoint) -> StillPoint) -> Mark {
        let map_box = |bounds: StillRect| StillRect::from_corners(map(StillPoint { x: bounds.left, y: bounds.top }), map(StillPoint { x: bounds.right, y: bounds.bottom }));
        let kind = match &self.kind {
            MarkKind::Pen { points } => MarkKind::Pen { points: points.iter().map(|point| map(*point)).collect() },
            MarkKind::Highlighter { points } => MarkKind::Highlighter { points: points.iter().map(|point| map(*point)).collect() },
            MarkKind::Arrow { from, to, line } => MarkKind::Arrow { from: map(*from), to: map(*to), line: *line },
            MarkKind::Rectangle { bounds } => MarkKind::Rectangle { bounds: map_box(*bounds) },
            MarkKind::Ellipse { bounds } => MarkKind::Ellipse { bounds: map_box(*bounds) },
            MarkKind::Text { bounds, text, plate } => MarkKind::Text { bounds: map_box(*bounds), text: text.clone(), plate: *plate },
            MarkKind::Step { centre } => MarkKind::Step { centre: map(*centre) },
            MarkKind::Solid { bounds } => MarkKind::Solid { bounds: map_box(*bounds) },
            MarkKind::Mosaic { bounds, block } => MarkKind::Mosaic { bounds: map_box(*bounds), block: *block },
        };
        Mark { kind, ..self.clone() }
    }

    /// The mark moved by (`dx`, `dy`).
    pub fn moved(&self, dx: f32, dy: f32) -> Mark {
        self.mapped(|point| StillPoint { x: point.x + dx, y: point.y + dy })
    }

    /// The mark stretched so its frame becomes `target`. A box takes the
    /// target whole, so one that had no width or height grows. A stroke with
    /// none on an axis cannot tell its points apart there, so it only moves.
    pub fn fitted(&self, target: StillRect) -> Mark {
        let kind = match &self.kind {
            MarkKind::Rectangle { .. } => Some(MarkKind::Rectangle { bounds: target }),
            MarkKind::Ellipse { .. } => Some(MarkKind::Ellipse { bounds: target }),
            MarkKind::Text { text, plate, .. } => Some(MarkKind::Text { bounds: target, text: text.clone(), plate: *plate }),
            MarkKind::Solid { .. } => Some(MarkKind::Solid { bounds: target }),
            MarkKind::Mosaic { block, .. } => Some(MarkKind::Mosaic { bounds: target, block: *block }),
            _ => None,
        };
        if let Some(kind) = kind {
            return Mark { kind, ..self.clone() };
        }
        let from = self.frame();
        let scale = |old: f32, size: f32, origin: f32, to_origin: f32, to_size: f32| {
            if size > 0.0 { to_origin + (old - origin) * to_size / size } else { to_origin }
        };
        self.mapped(|point| StillPoint {
            x: scale(point.x, from.width(), from.left, target.left, target.width()),
            y: scale(point.y, from.height(), from.top, target.top, target.height()),
        })
    }
}

const EMPTY: StillRect = StillRect { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 };

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Mark, MarkId, MarkKind, StillPoint, StillRect};
    use crate::screen_tools::session::frame_set::Pixel;

    const INK: Pixel = Pixel { red: 255, green: 107, blue: 0 };

    fn point(x: f32, y: f32) -> StillPoint {
        StillPoint { x, y }
    }

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> StillRect {
        StillRect { left, top, right, bottom }
    }

    #[test]
    fn a_rectangle_s_and_an_ellipse_s_outer_edge_is_their_bounds() {
        let outline = Mark::new(MarkId(1), MarkKind::Rectangle { bounds: rect(10.0, 10.0, 30.0, 20.0) }, INK, 4.0);
        assert_eq!(outline.bounds(), rect(10.0, 10.0, 30.0, 20.0));
        let oval = Mark::new(MarkId(6), MarkKind::Ellipse { bounds: rect(10.0, 10.0, 30.0, 20.0) }, INK, 4.0);
        assert_eq!(oval.bounds(), rect(10.0, 10.0, 30.0, 20.0));
        let block = Mark::new(MarkId(2), MarkKind::Solid { bounds: rect(10.0, 10.0, 30.0, 20.0) }, INK, 4.0);
        assert_eq!(block.bounds(), rect(10.0, 10.0, 30.0, 20.0));
    }

    #[test]
    fn an_arrow_s_bounds_reach_the_wings_of_its_head() {
        let arrow = Mark::new(MarkId(7), MarkKind::Arrow { from: point(0.0, 50.0), to: point(100.0, 50.0), line: false }, INK, 4.0);
        let bounds = arrow.bounds();
        assert_eq!((bounds.top, bounds.bottom, bounds.right), (42.0, 58.0, 102.0));
        let line = Mark::new(MarkId(8), MarkKind::Arrow { from: point(0.0, 50.0), to: point(100.0, 50.0), line: true }, INK, 4.0);
        assert_eq!((line.bounds().top, line.bounds().bottom), (48.0, 52.0));
    }

    #[test]
    fn a_flat_box_grows_when_fitted_to_a_taller_frame_and_a_bad_number_is_seen() {
        let flat = Mark::new(MarkId(9), MarkKind::Rectangle { bounds: rect(0.0, 5.0, 20.0, 5.0) }, INK, 2.0);
        assert_eq!(flat.fitted(rect(0.0, 5.0, 20.0, 15.0)).frame(), rect(0.0, 5.0, 20.0, 15.0));
        assert!(flat.is_finite());
        let bad = Mark::new(MarkId(10), MarkKind::Pen { points: vec![point(0.0, 0.0), point(f32::NAN, 1.0)] }, INK, 2.0);
        assert!(!bad.is_finite());
        assert!(!Mark::new(MarkId(11), MarkKind::Step { centre: point(1.0, 1.0) }, INK, f32::INFINITY).is_finite());
    }

    #[test]
    fn a_move_keeps_the_shape_and_the_id() {
        let arrow = Mark::new(MarkId(3), MarkKind::Arrow { from: point(0.0, 0.0), to: point(10.0, 5.0), line: false }, INK, 3.0);
        let moved = arrow.moved(5.0, -2.0);
        assert_eq!(moved.id, arrow.id);
        assert_eq!(moved.kind, MarkKind::Arrow { from: point(5.0, -2.0), to: point(15.0, 3.0), line: false });
    }

    #[test]
    fn fitting_a_stroke_to_a_new_frame_scales_each_axis() {
        let pen = Mark::new(MarkId(4), MarkKind::Pen { points: vec![point(0.0, 0.0), point(10.0, 10.0), point(20.0, 0.0)] }, INK, 2.0);
        let fitted = pen.fitted(rect(100.0, 100.0, 120.0, 105.0));
        assert_eq!(fitted.kind, MarkKind::Pen { points: vec![point(100.0, 100.0), point(110.0, 105.0), point(120.0, 100.0)] });
        let flat = Mark::new(MarkId(5), MarkKind::Pen { points: vec![point(0.0, 3.0), point(10.0, 3.0)] }, INK, 2.0);
        assert_eq!(flat.fitted(rect(0.0, 9.0, 20.0, 9.0)).frame(), rect(0.0, 9.0, 20.0, 9.0), "no height to stretch");
    }
}
