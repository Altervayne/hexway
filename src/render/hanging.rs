//! What hangs from a line that runs the whole width of a window: the outline
//! of the bar, the notch and a card under it, all one shape. Its left side is
//! two curves joined by a straight wall, the right side their mirror, so any
//! size of it is the same path and one can turn into another. The content, the
//! line that lights its foot and the clip of its glass are all drawn from it.
//! Pure data.

// -- Crate Imports --
use super::canvas_path::OwnedPath;
use super::geometry::LogicalPoint;

/// How many steps a curve is cut into to say how wide the outline is.
const CURVE_STEPS: usize = 16;

/// The outline, in one unit throughout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hanging {
    /// How far down the line runs.
    pub line: f32,
    /// Halfway across what hangs from it.
    pub middle: f32,
    /// The left side from the line to the foot, no point left of the one
    /// before: a curve through the first four, a wall to the fifth, a curve
    /// through the last four.
    pub left: [LogicalPoint; 8],
}

impl Hanging {
    fn mirrored(&self, point: LogicalPoint) -> LogicalPoint {
        LogicalPoint { x: 2.0 * self.middle - point.x, y: point.y }
    }

    /// Go along the line's foot from its first point to its last.
    fn go_round(&self, path: &mut OwnedPath) {
        let left = self.left;
        let right = left.map(|point| self.mirrored(point));
        path.line_to(left[0]).cubic_to(left[1], left[2], left[3]);
        path.line_to(left[4]).cubic_to(left[5], left[6], left[7]);
        path.line_to(right[7]).cubic_to(right[6], right[5], right[4]);
        path.line_to(right[3]).cubic_to(right[2], right[1], right[0]);
    }

    /// The line across `width`, round what hangs from it.
    pub fn line_path(&self, width: f32) -> OwnedPath {
        let mut path = OwnedPath::new();
        path.move_to(LogicalPoint { x: 0.0, y: self.line });
        self.go_round(&mut path);
        path.line_to(LogicalPoint { x: width, y: self.line });
        path
    }

    /// Everything over the line across `width`, up to the window's top.
    pub fn ground_path(&self, width: f32) -> OwnedPath {
        let mut path = self.line_path(width);
        path.line_to(LogicalPoint { x: width, y: 0.0 }).line_to(LogicalPoint { x: 0.0, y: 0.0 }).close();
        path
    }

    /// Where the outline is at `down`, from its left to its right; `None` over
    /// the line and under the foot.
    pub fn across(&self, down: f32) -> Option<(f32, f32)> {
        let [start, .., foot] = self.left;
        if !(start.y..=foot.y).contains(&down) || foot.y <= start.y {
            return None;
        }
        let points = self.side();
        let pair = points.windows(2).find(|pair| (pair[0].y..=pair[1].y).contains(&down))?;
        let share = (down - pair[0].y) / (pair[1].y - pair[0].y).max(f32::EPSILON);
        let left = pair[0].x + (pair[1].x - pair[0].x) * share.clamp(0.0, 1.0);
        Some((left, 2.0 * self.middle - left))
    }

    /// The left side as straight steps.
    fn side(&self) -> Vec<LogicalPoint> {
        let curve = |points: [LogicalPoint; 4]| {
            (0..=CURVE_STEPS).map(move |step| {
                let along = step as f32 / CURVE_STEPS as f32;
                let back = 1.0 - along;
                let share = [back * back * back, 3.0 * back * back * along, 3.0 * back * along * along, along * along * along];
                let sum = |part: fn(LogicalPoint) -> f32| points.iter().zip(share).map(|(point, share)| part(*point) * share).sum();
                LogicalPoint { x: sum(|point| point.x), y: sum(|point| point.y) }
            })
        };
        let [first, second, third, fourth, fifth, sixth, seventh, eighth] = self.left;
        curve([first, second, third, fourth]).chain(curve([fifth, sixth, seventh, eighth])).collect()
    }

    /// The same outline with every length `scale` times as long, then moved
    /// by `offset`.
    pub(super) fn placed(&self, scale: f32, offset: (f32, f32)) -> Hanging {
        let at = |point: LogicalPoint| LogicalPoint { x: point.x * scale + offset.0, y: point.y * scale + offset.1 };
        Hanging { line: self.line * scale + offset.1, middle: self.middle * scale + offset.0, left: self.left.map(at) }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Hanging;
    use crate::render::LogicalPoint;

    /// A square block of 100 by 40 under a line at 30.
    fn block() -> Hanging {
        let at = |x: f32, y: f32| LogicalPoint { x, y };
        let (top, foot) = (at(50.0, 30.0), at(50.0, 70.0));
        Hanging { line: 30.0, middle: 100.0, left: [top, top, top, top, foot, foot, foot, foot] }
    }

    #[test]
    fn it_says_how_wide_it_is_between_the_line_and_its_foot_and_nothing_elsewhere() {
        assert_eq!(block().across(50.0), Some((50.0, 150.0)));
        assert_eq!((block().across(29.0), block().across(71.0)), (None, None));
        let mut sloped = block();
        for (index, point) in sloped.left.iter_mut().enumerate().skip(4) {
            *point = LogicalPoint { x: 50.0 + (index - 4) as f32 * 4.0, y: 58.0 + (index - 4) as f32 * 4.0 };
        }
        let (left, right) = sloped.across(64.0).expect("in its foot");
        assert!((left - 56.0).abs() < 0.1 && (left + right - 200.0).abs() < 0.01, "{left}, {right}");
    }

    #[test]
    fn a_larger_scale_moves_every_part_alike() {
        let placed = block().placed(1.5, (-10.0, 4.0));
        assert_eq!((placed.line, placed.middle), (49.0, 140.0));
        assert_eq!(placed.across(79.0), Some((65.0, 215.0)));
    }
}
