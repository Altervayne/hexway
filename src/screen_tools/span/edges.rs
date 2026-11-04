//! The edge finder: from a point, scan the frozen pixels outward along one
//! axis until a pixel differs from the point's own colour past the
//! tolerance, or the source holds no more pixels. The two stops bound the run
//! of like pixels through the point; their outer sides are the edges. Read
//! through a whole frame set the scan carries on into the neighbouring
//! screen; read through one frame it stops at that screen's edge.

// -- Crate Imports --
use super::super::session::frame_set::{Pixel, PixelSource, VirtualPoint};

/// How far a channel may stray before a pixel counts as another colour.
pub const EDGE_TOLERANCE: u8 = 16;

/// The axis a scan runs along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Along a row: the run's ends are columns.
    Horizontal,
    /// Along a column: the run's ends are rows.
    Vertical,
}

/// A run of pixels along one axis, both ends included, in desktop pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub start: i32,
    pub end: i32,
}

impl Run {
    /// How many pixels the run holds.
    #[cfg_attr(not(test), expect(dead_code, reason = "no measurement is read yet"))]
    pub fn length(self) -> u32 {
        (self.end - self.start + 1) as u32
    }
}

/// Whether `first` and `second` are different colours: some channel differs
/// by more than the tolerance.
pub fn differs(first: Pixel, second: Pixel) -> bool {
    let apart = |one: u8, other: u8| one.abs_diff(other) > EDGE_TOLERANCE;
    apart(first.red, second.red) || apart(first.green, second.green) || apart(first.blue, second.blue)
}

/// The point `steps` pixels from `point` along `axis`.
fn step(point: VirtualPoint, axis: Axis, steps: i32) -> VirtualPoint {
    match axis {
        Axis::Horizontal => VirtualPoint { x: point.x + steps, y: point.y },
        Axis::Vertical => VirtualPoint { x: point.x, y: point.y + steps },
    }
}

fn along(point: VirtualPoint, axis: Axis) -> i32 {
    match axis {
        Axis::Horizontal => point.x,
        Axis::Vertical => point.y,
    }
}

/// The run of pixels like the one at `point` through it along `axis`, or
/// `None` when the source holds no pixel there.
pub fn run_through(source: &impl PixelSource, point: VirtualPoint, axis: Axis) -> Option<Run> {
    let origin = source.pixel(point)?;
    let like = |steps: i32| source.pixel(step(point, axis, steps)).is_some_and(|pixel| !differs(pixel, origin));
    let mut before = 0;
    while like(before - 1) {
        before -= 1;
    }
    let mut after = 0;
    while like(after + 1) {
        after += 1;
    }
    let middle = along(point, axis);
    Some(Run {
        start: middle + before,
        end: middle + after,
    })
}

/// How far along it an edge runs: the edge lies between the line of pixels
/// through `inside` and the next line out, `outside`, across `axis`
/// (`Horizontal` for an edge between two columns). From `at` the run grows
/// while the pixels on the two sides still differ, so it covers the edge's
/// own length, not the whole screen.
#[cfg_attr(not(test), expect(dead_code, reason = "no snapped edge is drawn yet"))]
pub fn edge_run(source: &impl PixelSource, axis: Axis, inside: i32, outside: i32, at: i32) -> Run {
    let point_at = |line: i32, position: i32| match axis {
        Axis::Horizontal => VirtualPoint { x: line, y: position },
        Axis::Vertical => VirtualPoint { x: position, y: line },
    };
    let split = |position: i32| match (source.pixel(point_at(inside, position)), source.pixel(point_at(outside, position))) {
        (Some(near), Some(far)) => differs(near, far),
        _ => false,
    };
    let mut start = at;
    while split(start - 1) {
        start -= 1;
    }
    let mut end = at;
    while split(end + 1) {
        end += 1;
    }
    Run { start, end }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Axis, Pixel, Run, differs, edge_run, run_through};
    use crate::screen_tools::session::frame_set::{FrameSet, PixelSource, VirtualRect};
    use crate::screen_tools::test_support::{GREY, ORANGE, TEAL, painted, point, solid};

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    #[test]
    fn a_colour_differs_only_past_the_tolerance_on_some_channel() {
        let base = Pixel { red: 100, green: 100, blue: 100 };
        assert!(!differs(base, Pixel { red: 116, green: 84, blue: 100 }), "sixteen either way is alike");
        assert!(differs(base, Pixel { red: 117, green: 100, blue: 100 }));
        assert!(differs(base, Pixel { red: 100, green: 100, blue: 83 }));
        assert!(!differs(base, base));
    }

    #[test]
    fn a_run_ends_at_the_pixels_before_each_edge() {
        // An orange swatch from column 30 to 69 and row 20 to 39 on grey.
        let frame = painted((0, 0), (100, 60), 96, GREY, &[(area(30, 20, 70, 40), ORANGE)]);
        assert_eq!(run_through(&frame, point(50, 30), Axis::Horizontal), Some(Run { start: 30, end: 69 }));
        assert_eq!(run_through(&frame, point(50, 30), Axis::Vertical), Some(Run { start: 20, end: 39 }));
        assert_eq!(run_through(&frame, point(10, 30), Axis::Horizontal), Some(Run { start: 0, end: 29 }), "the gap to the swatch");
        assert_eq!(Run { start: 30, end: 69 }.length(), 40);
        assert_eq!(run_through(&frame, point(100, 30), Axis::Horizontal), None, "past the frame");
    }

    #[test]
    fn a_soft_gradient_within_the_tolerance_is_one_run() {
        let shapes: Vec<(VirtualRect, Pixel)> = (0..10)
            .map(|column| {
                let level = 100 + column as u8 * 3;
                (area(column, 0, column + 1, 1), Pixel { red: level, green: level, blue: level })
            })
            .collect();
        let frame = painted((0, 0), (10, 1), 96, GREY, &shapes);
        // Levels climb three a column: column 5 (115) is within 16 of column
        // 0 (100), column 6 (118) is not.
        assert_eq!(run_through(&frame, point(0, 0), Axis::Horizontal), Some(Run { start: 0, end: 5 }));
    }

    #[test]
    fn the_scan_crosses_a_seam_through_the_frame_set_and_stops_at_one_frame_s_edge() {
        // Two screens side by side, both grey, with a teal block starting 100
        // pixels into the second.
        let left = solid((0, 0), (1920, 100), 144, GREY);
        let right = painted((1920, 0), (1280, 100), 96, GREY, &[(area(2020, 0, 3200, 100), TEAL)]);
        let desk = FrameSet::new(vec![left, right]);
        assert_eq!(run_through(&desk, point(1900, 50), Axis::Horizontal), Some(Run { start: 0, end: 2019 }));
        let one_screen = &desk.frames()[0];
        assert_eq!(run_through(one_screen, point(1900, 50), Axis::Horizontal), Some(Run { start: 0, end: 1919 }));
        assert!(desk.pixel(point(1920, 50)).is_some());
    }

    #[test]
    fn an_edge_runs_as_far_as_its_two_sides_differ() {
        // A swatch's left edge between columns 29 (grey) and 30 (orange),
        // rows 20 to 39.
        let frame = painted((0, 0), (100, 60), 96, GREY, &[(area(30, 20, 70, 40), ORANGE)]);
        assert_eq!(edge_run(&frame, Axis::Horizontal, 30, 29, 25), Run { start: 20, end: 39 });
        // Its top edge between rows 20 (orange) and 19 (grey), columns 30 to 69.
        assert_eq!(edge_run(&frame, Axis::Vertical, 20, 19, 50), Run { start: 30, end: 69 });
    }
}
