//! Hexspan's three measurements over the frozen frames, in screen pixels.
//! Spacing reaches from the pointer to the nearest edge in each direction:
//! the run of like pixels through it, both ways, ends included. Line measures
//! between two pixels, Shift turning it to the nearest 0, 45 or 90 degrees;
//! a level or upright line counts the pixels it covers, a slanted one the
//! distance between its end pixels. Box measures the rectangle two corner
//! pixels span. A dragged end within 8 DIP of an edge snaps to it. A
//! measurement stays on the screen where it began: an end dragged past that
//! screen's edge stops on its last pixel, and says so.

// -- Std Imports --
use std::f64::consts::{FRAC_PI_4, SQRT_2};

// -- Crate Imports --
use super::super::session::frame_set::{PixelSource, VirtualPoint, VirtualRect};
use super::edges::{Axis, Run, run_through};
use super::units::{Decimals, STANDARD_DPI};

/// How near an edge, in DIPs, a dragged end snaps to it.
const SNAP_REACH: u32 = 8;

/// Which end of the run of like pixels under it an end snapped to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The left or top end.
    Start,
    /// The right or bottom end.
    End,
}

/// An end of a measurement, and the edge it snapped to on each axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnappedPoint {
    pub point: VirtualPoint,
    pub snapped_x: Option<Side>,
    pub snapped_y: Option<Side>,
}

impl SnappedPoint {
    /// An end that snapped to nothing.
    pub fn free(point: VirtualPoint) -> SnappedPoint {
        SnappedPoint {
            point,
            snapped_x: None,
            snapped_y: None,
        }
    }

    #[cfg_attr(not(test), expect(dead_code, reason = "no measurement is drawn yet"))]
    pub fn is_snapped(self) -> bool {
        self.snapped_x.is_some() || self.snapped_y.is_some()
    }
}

/// What a measurement reads, in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(test), expect(dead_code, reason = "no measurement is read yet"))]
pub enum Reading {
    /// A width by a height: Spacing and Box.
    Size { width: u32, height: u32 },
    /// A line's length, and whether it is level or upright.
    Length { pixels: f64, straight: bool },
}

impl Reading {
    /// How many decimals the reading's numbers show: a slanted line's
    /// length always one, anything else whole when exact.
    pub fn decimals(self) -> Decimals {
        match self {
            Reading::Length { straight: false, .. } => Decimals::AlwaysOne,
            _ => Decimals::WholeWhenExact,
        }
    }
}

// ############
// # Snapping #
// ############

/// How near an edge a dragged end snaps on a screen of `dpi`, in its pixels.
#[cfg_attr(not(test), expect(dead_code, reason = "no measurement is dragged yet"))]
pub fn snap_reach(dpi: u32) -> i32 {
    ((SNAP_REACH * dpi + STANDARD_DPI / 2) / STANDARD_DPI) as i32
}

/// Where a dragged end lands, and whether the screen's edge stopped it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DraggedEnd {
    pub end: SnappedPoint,
    pub clamped: bool,
}

/// The end for a pointer at `pointer`: kept on `screen`, the screen the
/// measurement began on, then snapped within `reach` pixels of an edge
/// unless snapping is off (`None`).
#[cfg_attr(not(test), expect(dead_code, reason = "no measurement is dragged yet"))]
pub fn drag_end(source: &impl PixelSource, screen: VirtualRect, pointer: VirtualPoint, reach: Option<i32>) -> DraggedEnd {
    let (point, clamped) = screen.clamp(pointer);
    let end = match reach {
        Some(reach) => snap_point(source, screen, point, reach),
        None => SnappedPoint::free(point),
    };
    DraggedEnd { end, clamped }
}

/// `point` moved onto a nearby edge on each axis: within `reach` pixels of
/// an end of the run of like pixels through it, it goes to that end's last
/// pixel. A run that ends at the screen's own edge ends at no edge.
pub fn snap_point(source: &impl PixelSource, screen: VirtualRect, point: VirtualPoint, reach: i32) -> SnappedPoint {
    let mut snapped = SnappedPoint::free(point);
    if let Some(row) = run_through(source, point, Axis::Horizontal) {
        if let Some((x, side)) = nearest_end(row, point.x, reach, screen.left, screen.right) {
            snapped.point.x = x;
            snapped.snapped_x = Some(side);
        }
    }
    if let Some(column) = run_through(source, point, Axis::Vertical) {
        if let Some((y, side)) = nearest_end(column, point.y, reach, screen.top, screen.bottom) {
            snapped.point.y = y;
            snapped.snapped_y = Some(side);
        }
    }
    snapped
}

/// The end of `run` within `reach` of `at`, the far end first, unless it is
/// the screen's first pixel or the one before `past_last`.
fn nearest_end(run: Run, at: i32, reach: i32, first: i32, past_last: i32) -> Option<(i32, Side)> {
    if run.end - at < reach && run.end < past_last - 1 {
        Some((run.end, Side::End))
    } else if at - run.start < reach && run.start > first {
        Some((run.start, Side::Start))
    } else {
        None
    }
}

// ################
// # Measurements #
// ################

/// Spacing: the runs of like pixels through the pointer, both ways.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spacing {
    pub horizontal: Run,
    pub vertical: Run,
}

impl Spacing {
    #[cfg_attr(not(test), expect(dead_code, reason = "no measurement is read yet"))]
    pub fn reading(self) -> Reading {
        Reading::Size {
            width: self.horizontal.length(),
            height: self.vertical.length(),
        }
    }
}

/// The spacing around `point`, or `None` where the source holds no pixel.
#[cfg_attr(not(test), expect(dead_code, reason = "no measurement is drawn yet"))]
pub fn spacing_at(source: &impl PixelSource, point: VirtualPoint) -> Option<Spacing> {
    Some(Spacing {
        horizontal: run_through(source, point, Axis::Horizontal)?,
        vertical: run_through(source, point, Axis::Vertical)?,
    })
}

/// A line between two end pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineMeasure {
    pub from: SnappedPoint,
    pub to: SnappedPoint,
}

impl LineMeasure {
    /// The line from `from` to `to`. With `lock` (Shift held), `to` turns to
    /// the nearest 0, 45 or 90 degrees about `from`, shortened to stay on
    /// `screen`, and no longer counts as snapped.
    #[cfg_attr(not(test), expect(dead_code, reason = "no measurement is dragged yet"))]
    pub fn new(from: SnappedPoint, to: SnappedPoint, lock: bool, screen: VirtualRect) -> LineMeasure {
        let to = if lock { SnappedPoint::free(locked_end(from.point, to.point, screen)) } else { to };
        LineMeasure { from, to }
    }

    /// Whether the line is level or upright.
    #[cfg_attr(not(test), expect(dead_code, reason = "no measurement is read yet"))]
    pub fn is_straight(self) -> bool {
        self.from.point.x == self.to.point.x || self.from.point.y == self.to.point.y
    }

    /// The pixels the line spans across and down, ends included.
    #[cfg_attr(not(test), expect(dead_code, reason = "no measurement is read yet"))]
    pub fn spans(self) -> (u32, u32) {
        (
            self.from.point.x.abs_diff(self.to.point.x) + 1,
            self.from.point.y.abs_diff(self.to.point.y) + 1,
        )
    }

    #[cfg_attr(not(test), expect(dead_code, reason = "no measurement is read yet"))]
    pub fn reading(self) -> Reading {
        let (across, down) = self.spans();
        if self.is_straight() {
            return Reading::Length {
                pixels: f64::from(across.max(down)),
                straight: true,
            };
        }
        Reading::Length {
            pixels: f64::from(across - 1).hypot(f64::from(down - 1)),
            straight: false,
        }
    }
}

/// `to` turned about `from` to the nearest 0, 45 or 90 degrees, its length
/// kept, then shortened along that direction to stay on `screen`.
fn locked_end(from: VirtualPoint, to: VirtualPoint, screen: VirtualRect) -> VirtualPoint {
    let (across, down) = (f64::from(to.x - from.x), f64::from(to.y - from.y));
    let octant = (down.atan2(across) / FRAC_PI_4).round() as i32;
    let (step_x, step_y) = match octant.rem_euclid(8) {
        0 => (1, 0),
        1 => (1, 1),
        2 => (0, 1),
        3 => (-1, 1),
        4 => (-1, 0),
        5 => (-1, -1),
        6 => (0, -1),
        _ => (1, -1),
    };
    let length = across.hypot(down);
    let diagonal = step_x != 0 && step_y != 0;
    let mut steps = if diagonal { (length / SQRT_2).round() } else { length.round() } as i32;
    let room = |step: i32, at: i32, first: i32, past_last: i32| match step {
        1 => past_last - 1 - at,
        -1 => at - first,
        _ => i32::MAX,
    };
    steps = steps
        .min(room(step_x, from.x, screen.left, screen.right))
        .min(room(step_y, from.y, screen.top, screen.bottom))
        .max(0);
    VirtualPoint {
        x: from.x + step_x * steps,
        y: from.y + step_y * steps,
    }
}

/// A box between two corner pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoxMeasure {
    /// The pixels it covers, right and bottom exclusive.
    pub area: VirtualRect,
}

impl BoxMeasure {
    /// The box whose opposite corner pixels are `from` and `to`, both inside.
    #[cfg_attr(not(test), expect(dead_code, reason = "no measurement is dragged yet"))]
    pub fn between(from: VirtualPoint, to: VirtualPoint) -> BoxMeasure {
        BoxMeasure {
            area: VirtualRect {
                left: from.x.min(to.x),
                top: from.y.min(to.y),
                right: from.x.max(to.x) + 1,
                bottom: from.y.max(to.y) + 1,
            },
        }
    }

    #[cfg_attr(not(test), expect(dead_code, reason = "no measurement is read yet"))]
    pub fn reading(self) -> Reading {
        Reading::Size {
            width: (self.area.right - self.area.left) as u32,
            height: (self.area.bottom - self.area.top) as u32,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BoxMeasure, LineMeasure, Reading, Side, SnappedPoint, drag_end, snap_point, snap_reach, spacing_at};
    use crate::screen_tools::session::frame_set::{Frame, VirtualRect};
    use crate::screen_tools::span::edges::Run;
    use crate::screen_tools::span::units::Decimals;
    use crate::screen_tools::test_support::{GREY, ORANGE, TEAL, painted, point};

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    const SCREEN: VirtualRect = VirtualRect { left: 0, top: 0, right: 1200, bottom: 600 };

    /// A 150 percent screen with two swatches of 200 x 80 DIP, 300 x 120
    /// pixels: orange from column 132, teal from column 456, rows 282 to 401.
    fn swatches() -> Frame<Vec<u8>> {
        let shapes = [(area(132, 282, 432, 402), ORANGE), (area(456, 282, 756, 402), TEAL)];
        painted((0, 0), (1200, 600), 144, GREY, &shapes)
    }

    #[test]
    fn spacing_reaches_the_nearest_edge_each_way() {
        let frame = swatches();
        let inside = spacing_at(&frame, point(243, 340)).expect("on the screen");
        assert_eq!(inside.reading(), Reading::Size { width: 300, height: 120 }, "the orange swatch");
        let between = spacing_at(&frame, point(444, 340)).expect("on the screen");
        assert_eq!(between.horizontal, Run { start: 432, end: 455 }, "the gap between the swatches");
        assert_eq!(between.vertical, Run { start: 0, end: 599 }, "grey from top to bottom");
        assert!(spacing_at(&frame, point(1200, 10)).is_none());
    }

    #[test]
    fn a_dragged_end_snaps_within_8_dip_of_an_edge() {
        let frame = swatches();
        assert_eq!((snap_reach(96), snap_reach(120), snap_reach(144)), (8, 10, 12));
        let reach = Some(snap_reach(144));
        let near_left = drag_end(&frame, SCREEN, point(460, 340), reach).end;
        assert_eq!(near_left.point, point(456, 340));
        assert_eq!((near_left.snapped_x, near_left.snapped_y), (Some(Side::Start), None));
        let near_corner = drag_end(&frame, SCREEN, point(750, 397), reach).end;
        assert_eq!(near_corner.point, point(755, 401), "the last pixel inside on both axes");
        assert_eq!((near_corner.snapped_x, near_corner.snapped_y), (Some(Side::End), Some(Side::End)));
        let far = drag_end(&frame, SCREEN, point(600, 340), reach).end;
        assert_eq!(far, SnappedPoint::free(point(600, 340)), "the middle of the swatch");
        let off = drag_end(&frame, SCREEN, point(460, 340), None).end;
        assert!(!off.is_snapped(), "snapping off");
    }

    #[test]
    fn the_screen_s_own_edge_is_no_edge_to_snap_to() {
        let frame = swatches();
        let corner = snap_point(&frame, SCREEN, point(3, 3), 12);
        assert_eq!(corner, SnappedPoint::free(point(3, 3)));
        let far_corner = snap_point(&frame, SCREEN, point(1196, 596), 12);
        assert_eq!(far_corner, SnappedPoint::free(point(1196, 596)));
    }

    #[test]
    fn an_end_dragged_past_the_screen_stops_on_its_last_pixel_and_says_so() {
        let frame = swatches();
        let past = drag_end(&frame, SCREEN, point(1500, 420), None);
        assert_eq!((past.end.point, past.clamped), (point(1199, 420), true));
        let above = drag_end(&frame, SCREEN, point(300, -40), None);
        assert_eq!((above.end.point, above.clamped), (point(300, 0), true));
        assert!(!drag_end(&frame, SCREEN, point(300, 40), None).clamped);
        let edge_box = BoxMeasure::between(point(1100, 250), past.end.point);
        assert_eq!(edge_box.area.right, SCREEN.right, "a box at the screen's edge ends on it");
    }

    #[test]
    fn a_level_line_counts_the_pixels_it_covers() {
        let line = LineMeasure::new(SnappedPoint::free(point(456, 340)), SnappedPoint::free(point(755, 340)), false, SCREEN);
        assert!(line.is_straight());
        assert_eq!(line.reading(), Reading::Length { pixels: 300.0, straight: true });
        assert_eq!(line.reading().decimals(), Decimals::WholeWhenExact);
        let upright = LineMeasure::new(SnappedPoint::free(point(10, 401)), SnappedPoint::free(point(10, 282)), false, SCREEN);
        assert_eq!(upright.reading(), Reading::Length { pixels: 120.0, straight: true });
    }

    #[test]
    fn a_slanted_line_reads_the_distance_between_its_ends_and_spans_both_ways() {
        let line = LineMeasure::new(SnappedPoint::free(point(100, 100)), SnappedPoint::free(point(400, 500)), false, SCREEN);
        assert!(!line.is_straight());
        assert_eq!(line.reading(), Reading::Length { pixels: 500.0, straight: false });
        assert_eq!(line.reading().decimals(), Decimals::AlwaysOne, "even an exact slanted length");
        assert_eq!(line.spans(), (301, 401));
    }

    #[test]
    fn shift_locks_a_line_to_0_45_or_90_degrees_on_the_screen() {
        let from = SnappedPoint::free(point(100, 100));
        let lock = |x, y| LineMeasure::new(from, SnappedPoint::free(point(x, y)), true, SCREEN).to.point;
        assert_eq!(lock(300, 120), point(301, 100), "level, its length kept");
        assert_eq!(lock(90, 400), point(100, 400), "upright");
        assert_eq!(lock(300, 290), point(295, 295), "45 degrees down and right");
        assert_eq!(lock(-80, -70), point(0, 0), "45 degrees up and left, stopped by the corner");
        assert_eq!(lock(800, 760), point(599, 599), "shortened to stay on the screen, still at 45");
        let snapped_end = SnappedPoint { point: point(300, 120), snapped_x: Some(Side::End), snapped_y: None };
        assert!(!LineMeasure::new(from, snapped_end, true, SCREEN).to.is_snapped(), "a locked end is free");
        assert_eq!(LineMeasure::new(from, snapped_end, false, SCREEN).to, snapped_end);
    }

    #[test]
    fn a_box_spans_its_two_corner_pixels_whichever_way_it_was_drawn() {
        let forward = BoxMeasure::between(point(456, 282), point(755, 401));
        let backward = BoxMeasure::between(point(755, 401), point(456, 282));
        assert_eq!(forward, backward);
        assert_eq!(forward.reading(), Reading::Size { width: 300, height: 120 });
        assert_eq!(BoxMeasure::between(point(5, 5), point(5, 5)).reading(), Reading::Size { width: 1, height: 1 });
    }

    #[test]
    fn in_a_run_narrower_than_the_reach_the_far_end_wins() {
        // A teal stripe six pixels wide, columns 100 to 105, inside a 12 pixel reach of both its ends.
        let frame = painted((0, 0), (1200, 600), 144, GREY, &[(area(100, 0, 106, 600), TEAL)]);
        let end = snap_point(&frame, SCREEN, point(101, 300), 12);
        assert_eq!((end.point.x, end.snapped_x), (105, Some(Side::End)));
    }

    #[test]
    fn a_lock_turns_on_either_side_of_22_5_degrees() {
        // No two whole pixels lie exactly at 22.5 degrees (tan is irrational),
        // so the boundary is pinned from both sides: 414 over 1000 is 22.49,
        // 415 over 1000 is 22.54.
        let from = SnappedPoint::free(point(0, 0));
        let screen = VirtualRect { left: 0, top: 0, right: 3000, bottom: 3000 };
        let lock = |x, y| LineMeasure::new(from, SnappedPoint::free(point(x, y)), true, screen).to.point;
        assert_eq!(lock(1000, 414), point(1082, 0), "just under: level");
        let diagonal = lock(1000, 415);
        assert_eq!(diagonal.x, diagonal.y, "just over: 45 degrees");
        assert_eq!(diagonal, point(766, 766));
    }
}
