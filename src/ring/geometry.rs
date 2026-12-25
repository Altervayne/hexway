//! The ring's shape in ring units: one DIP at the medium size, measured from
//! the ring's centre, y down. Slots are spread evenly and clockwise, the first
//! one at the angle the ring starts from.

// -- Std Imports --
use std::ops::{Add, Sub};

/// The hub's radius, which is also the dead zone's.
pub(crate) const HUB_RADIUS: f64 = 34.0;
/// Pushing further than this from the centre enters a second ring, or leaves it.
pub(crate) const PUSH_DISTANCE: f64 = 190.0;

/// A comb cell's circumradius.
pub(crate) const CELL_RADIUS: f64 = 49.0;
/// How far along each edge a comb cell's corner is rounded.
pub(crate) const CELL_CORNER: f64 = 10.0;
/// A comb cell's content box, centred on the cell.
pub(crate) const CONTENT_WIDTH: f64 = 76.0;
pub(crate) const CONTENT_HEIGHT: f64 = 60.0;

// The least distance from the ring's centre to a cell's.
const ORBIT: f64 = 94.0;
/// The least space kept between two cells' sharp outlines.
pub(crate) const CELL_GAP: f64 = 4.0;
// The least a ring reaches from its centre on every side, whatever its cells.
const HUB_REACH: f64 = 44.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Point {
    pub(crate) x: f64,
    pub(crate) y: f64,
}

impl Point {
    pub(crate) const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// The point `radius` away in `angle`, degrees clockwise from up.
    pub(crate) fn polar(angle: f64, radius: f64) -> Self {
        let (sine, cosine) = angle.to_radians().sin_cos();
        Self::new(radius * sine, -radius * cosine)
    }

    pub(crate) fn distance_to(self, other: Self) -> f64 {
        (other.x - self.x).hypot(other.y - self.y)
    }

    /// The direction of `other` from here, degrees clockwise from up.
    pub(crate) fn angle_to(self, other: Self) -> f64 {
        (other.x - self.x).atan2(self.y - other.y).to_degrees().rem_euclid(360.0)
    }
}

impl Add for Point {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for Point {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rect {
    pub(crate) left: f64,
    pub(crate) top: f64,
    pub(crate) right: f64,
    pub(crate) bottom: f64,
}

impl Rect {
    /// Whether `point` is inside, the right and bottom edges not included.
    pub(super) fn contains(&self, point: Point) -> bool {
        (self.left..self.right).contains(&point.x) && (self.top..self.bottom).contains(&point.y)
    }
}

/// What the ring is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Shape {
    /// One hexagon per slot.
    #[default]
    Comb,
    /// One name plate per slot.
    Signposts,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cell {
    /// The direction that aims the slot, degrees clockwise from up.
    pub(crate) angle: f64,
    pub(crate) centre: Point,
    /// The box of what it shows; a signpost's whole plate.
    pub(crate) content: Rect,
    /// Where a signpost's spoke meets its plate. None on a comb cell.
    pub(crate) spoke: Option<Point>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Layout {
    pub(crate) cells: Vec<Cell>,
}

impl Layout {
    /// The hexagons of a ring of `count` slots, the first one at `from`.
    pub(crate) fn comb(count: usize, from: f64) -> Self {
        let orbit = orbit(count);
        let cells = (0..count)
            .map(|index| {
                let angle = slot_angle(index, count, from);
                let centre = Point::polar(angle, orbit);
                let content = Rect {
                    left: centre.x - CONTENT_WIDTH / 2.0,
                    top: centre.y - CONTENT_HEIGHT / 2.0,
                    right: centre.x + CONTENT_WIDTH / 2.0,
                    bottom: centre.y + CONTENT_HEIGHT / 2.0,
                };
                Cell { angle, centre, content, spoke: None }
            })
            .collect();
        Self { cells }
    }

    /// The signpost whose plate `point`, in ring units, is on. A comb cell
    /// needs no such question: all of it lies in its slot's direction.
    pub(super) fn plate_at(&self, point: Point) -> Option<usize> {
        self.cells.iter().position(|cell| cell.spoke.is_some() && cell.content.contains(point))
    }

    /// How far, in ring units, the signposts reach towards `angle`: nothing
    /// between two of them lies further that way.
    pub(super) fn reach(&self, angle: f64) -> f64 {
        let towards = Point::polar(angle, 1.0);
        let furthest = |low: f64, high: f64, along: f64| (low * along).max(high * along);
        let plates = self.cells.iter().filter(|cell| cell.spoke.is_some()).map(|cell| cell.content);
        plates.fold(0.0, |reach, plate| {
            reach.max(furthest(plate.left, plate.right, towards.x) + furthest(plate.top, plate.bottom, towards.y))
        })
    }

    /// The box around the hub and every cell's rounded outline.
    pub(crate) fn extent(&self) -> Rect {
        // A cell stands on a point: its sides are flat, and rounding takes a
        // quarter of the corner off the top and the bottom.
        let half_width = CELL_RADIUS * 60f64.to_radians().sin();
        let half_height = CELL_RADIUS - CELL_CORNER / 4.0;
        let hub = Rect { left: -HUB_REACH, top: -HUB_REACH, right: HUB_REACH, bottom: HUB_REACH };
        let bounds = self.cells.iter().map(|cell| match cell.spoke {
            Some(_) => cell.content,
            None => Rect {
                left: cell.centre.x - half_width,
                top: cell.centre.y - half_height,
                right: cell.centre.x + half_width,
                bottom: cell.centre.y + half_height,
            },
        });
        bounds.fold(hub, |reach, cell| Rect {
            left: reach.left.min(cell.left),
            top: reach.top.min(cell.top),
            right: reach.right.max(cell.right),
            bottom: reach.bottom.max(cell.bottom),
        })
    }
}

/// How far the cells of a ring of `count` slots sit from its centre: as near as
/// keeps neighbours apart whatever angle the ring starts from. The cells stay
/// upright while the ring turns, so the worst case has two neighbours corner to
/// corner, a full cell height and the gap apart.
fn orbit(count: usize) -> f64 {
    if count < 2 {
        return ORBIT;
    }
    let neighbours = 2.0 * CELL_RADIUS + CELL_GAP;
    let apart = neighbours / (2.0 * (std::f64::consts::PI / count as f64).sin());
    apart.max(ORBIT)
}

/// How far from the first ring's centre a second ring of `count` slots stands
/// when no pointer says where: where pushing would open it, or further when a
/// cell of its own would reach the first ring's hub.
pub(super) fn clear_distance(count: usize) -> f64 {
    PUSH_DISTANCE.max(orbit(count) + CELL_RADIUS + CELL_GAP + HUB_RADIUS)
}

/// The direction of slot `index` among `count`.
pub(crate) fn slot_angle(index: usize, count: usize, from: f64) -> f64 {
    (from + index as f64 * 360.0 / count as f64).rem_euclid(360.0)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::*;

    /// A sharp cell's corners.
    fn corners(centre: Point) -> [Point; 6] {
        std::array::from_fn(|corner| centre + Point::polar(60.0 * corner as f64, CELL_RADIUS))
    }

    fn to_segment(point: Point, start: Point, end: Point) -> f64 {
        let (along, to) = (end - start, point - start);
        let share = ((to.x * along.x + to.y * along.y) / (along.x * along.x + along.y * along.y)).clamp(0.0, 1.0);
        point.distance_to(start + Point::new(along.x * share, along.y * share))
    }

    /// The space between two sharp cells, below zero when they overlap.
    fn gap(a: Point, b: Point) -> f64 {
        // Both cells are the same upright hexagon: they overlap when their
        // centres are within a cell's width across all three pairs of sides.
        let width = 2.0 * CELL_RADIUS * 60f64.to_radians().sin();
        let between = b - a;
        let overlaps = [0.0, 60.0, 120.0_f64].iter().all(|side| {
            let (sine, cosine) = side.to_radians().sin_cos();
            (between.x * cosine + between.y * sine).abs() < width
        });
        if overlaps {
            return -1.0;
        }
        let (first, second) = (corners(a), corners(b));
        let mut least = f64::MAX;
        for (points, outline) in [(first, second), (second, first)] {
            for point in points {
                for side in 0..6 {
                    least = least.min(to_segment(point, outline[side], outline[(side + 1) % 6]));
                }
            }
        }
        least
    }

    /// The least space between two cells of a ring started at `from`.
    fn least_gap(count: usize, from: f64) -> f64 {
        let cells = Layout::comb(count, from).cells;
        let pairs = cells.iter().enumerate().flat_map(|(index, a)| cells[index + 1..].iter().map(move |b| (a, b)));
        pairs.map(|(a, b)| gap(a.centre, b.centre)).fold(f64::MAX, f64::min)
    }

    #[test]
    fn slots_spread_clockwise_from_the_top() {
        let layout = Layout::comb(4, 0.0);
        let angles: Vec<f64> = layout.cells.iter().map(|cell| cell.angle).collect();
        assert_eq!(angles, [0.0, 90.0, 180.0, 270.0]);
        let right = layout.cells[1].centre;
        assert!((right.x - 94.0).abs() < 1e-9 && right.y.abs() < 1e-9);
        assert_eq!(slot_angle(1, 4, 315.0), 45.0);
    }

    #[test]
    fn a_ring_widens_only_as_far_as_its_cells_need() {
        for (count, orbit) in [(1, 94.0), (5, 94.0), (6, 102.0), (7, 117.54), (8, 133.27)] {
            let layout = Layout::comb(count, 0.0);
            let from_centre = layout.cells[0].centre.distance_to(Point::default());
            assert!((from_centre - orbit).abs() < 0.01, "{count}: {from_centre}");
        }
    }

    #[test]
    fn cells_keep_their_gap_at_every_start_angle() {
        for count in 1..=8 {
            let least = (0..3600).map(|step| least_gap(count, f64::from(step) / 10.0)).fold(f64::MAX, f64::min);
            assert!(least >= CELL_GAP - 1e-6, "{count} slots: {least}");
            // A widened ring is no wider than its worst angle needs.
            assert!(count < 6 || least < CELL_GAP + 0.01, "{count} slots: {least}");
        }
    }

    #[test]
    fn no_cell_reaches_the_distance_that_pushes_into_a_second_ring() {
        for count in 1..=8 {
            for cell in Layout::comb(count, 0.0).cells {
                let reach = cell.centre.distance_to(Point::default()) + CELL_RADIUS;
                assert!(reach < PUSH_DISTANCE, "{count} slots: {reach}");
            }
        }
    }

    #[test]
    fn a_second_ring_at_its_clear_distance_leaves_the_first_hub_whole() {
        for count in 1..=8 {
            let hub = Point::new(0.0, clear_distance(count));
            for cell in Layout::comb(count, 180.0).cells {
                let gap = cell.centre.distance_to(hub) - CELL_RADIUS - HUB_RADIUS;
                assert!(gap >= CELL_GAP - 1e-6, "{count} slots: {gap}");
            }
        }
        assert_eq!(clear_distance(6), PUSH_DISTANCE, "no further than pushing where that is enough");
        assert!(clear_distance(8) > 220.0);
    }

    #[test]
    fn the_extent_holds_the_rounded_cells_and_never_less_than_the_hub() {
        let one = Layout::comb(1, 0.0).extent();
        assert_eq!((one.top, one.bottom, one.right), (-(94.0 + 46.5), 44.0, 44.0));
        let none = Layout::comb(0, 0.0).extent();
        assert_eq!(none, Rect { left: -44.0, top: -44.0, right: 44.0, bottom: 44.0 });
    }

    #[test]
    fn a_point_on_a_comb_cell_is_always_in_its_slot_s_direction() {
        for count in 1..=8 {
            let half = 180.0 / count as f64;
            for from in [0.0, 17.0, 45.0] {
                for cell in Layout::comb(count, from).cells {
                    for corner in corners(cell.centre) {
                        let off = (Point::default().angle_to(corner) - cell.angle + 180.0).rem_euclid(360.0) - 180.0;
                        assert!(off.abs() <= half + 1e-6, "{count}: {off}");
                    }
                }
            }
        }
        assert_eq!(Layout::comb(8, 0.0).plate_at(Point::new(0.0, -130.0)), None);
    }
}
