//! Where a drawn area's sides snap. A side within reach of a line it can
//! catch moves onto it: a window's frame, a child rectangle of one, or a
//! content edge, the boundary between two columns (or rows) whose pixels
//! differ along at least half the side's span. The nearest line wins, and a
//! frame wins a tie with a content edge, so a window's edge is never lost
//! to the text inside it. A content edge reports its own run, for the guide
//! drawn along it. Lines are read from the one screen the area is drawn on.

// -- Crate Imports --
use super::super::edges::{Axis, Run, differs, edge_run};
use super::super::session::frame_set::{Frame, PixelSource, VirtualPoint, VirtualRect};
use super::window_hits::HitWindow;

/// How far, in DIPs, a side reaches for a line to snap to.
const SNAP_REACH: u32 = 8;

/// The snap reach on a screen of `dpi`, in its pixels.
pub fn snap_reach(dpi: u32) -> i32 {
    ((SNAP_REACH * dpi + 48) / 96) as i32
}

/// A side of an area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    const ALL: [Side; 4] = [Side::Left, Side::Right, Side::Top, Side::Bottom];

    /// The axis a scan for this side's line runs across: `Horizontal` for a
    /// side between two columns.
    fn axis(self) -> Axis {
        match self {
            Side::Left | Side::Right => Axis::Horizontal,
            Side::Top | Side::Bottom => Axis::Vertical,
        }
    }
}

/// What a side caught.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Catch {
    /// A window's frame or a child rectangle's.
    Frame,
    /// A content edge, with its run along the boundary.
    Content(Run),
}

/// A side that snapped: which one, and what it caught.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnappedSide {
    pub side: Side,
    pub catch: Catch,
}

/// `area` with each side snapped within `reach` pixels, and the sides that
/// moved or already sat on a line. An axis whose two sides would meet keeps
/// its sides where they were.
pub fn snap_area<Pixels: AsRef<[u8]>>(
    frame: &Frame<Pixels>,
    windows: &[HitWindow],
    area: VirtualRect,
    reach: i32,
) -> (VirtualRect, Vec<SnappedSide>) {
    let mut snapped = area;
    let mut sides = Vec::new();
    for side in Side::ALL {
        if let Some((at, catch)) = nearest_line(frame, windows, area, side, reach) {
            set(&mut snapped, side, at);
            sides.push(SnappedSide { side, catch });
        }
    }
    if snapped.left >= snapped.right {
        (snapped.left, snapped.right) = (area.left, area.right);
        sides.retain(|found| !matches!(found.side, Side::Left | Side::Right));
    }
    if snapped.top >= snapped.bottom {
        (snapped.top, snapped.bottom) = (area.top, area.bottom);
        sides.retain(|found| !matches!(found.side, Side::Top | Side::Bottom));
    }
    (snapped, sides)
}

pub(super) fn position(area: VirtualRect, side: Side) -> i32 {
    match side {
        Side::Left => area.left,
        Side::Right => area.right,
        Side::Top => area.top,
        Side::Bottom => area.bottom,
    }
}

pub(super) fn set(area: &mut VirtualRect, side: Side, at: i32) {
    match side {
        Side::Left => area.left = at,
        Side::Right => area.right = at,
        Side::Top => area.top = at,
        Side::Bottom => area.bottom = at,
    }
}

/// The span a side runs along: rows for a left or right side, columns for a
/// top or bottom one, the end exclusive.
fn span(area: VirtualRect, side: Side) -> (i32, i32) {
    match side.axis() {
        Axis::Horizontal => (area.top, area.bottom),
        Axis::Vertical => (area.left, area.right),
    }
}

/// The line nearest `side` within `reach`, frames first among equals.
pub(super) fn nearest_line<Pixels: AsRef<[u8]>>(
    frame: &Frame<Pixels>,
    windows: &[HitWindow],
    area: VirtualRect,
    side: Side,
    reach: i32,
) -> Option<(i32, Catch)> {
    let here = position(area, side);
    let (from, to) = span(area, side);
    let frame_line = frame_lines(windows, side, (from, to))
        .filter(|line| (line - here).abs() <= reach)
        .min_by_key(|line| (line - here).abs());
    let content = content_line(frame, side, here, (from, to), reach);
    match (frame_line, content) {
        (Some(line), Some((edge, run))) if (edge - here).abs() < (line - here).abs() => Some((edge, Catch::Content(run))),
        (Some(line), _) => Some((line, Catch::Frame)),
        (None, Some((edge, run))) => Some((edge, Catch::Content(run))),
        (None, None) => None,
    }
}

/// Every frame and child line that could hold `side`: the lines across its
/// axis of each rectangle that overlaps the side's span.
fn frame_lines(windows: &[HitWindow], side: Side, (from, to): (i32, i32)) -> impl Iterator<Item = i32> + '_ {
    let rectangles = windows.iter().flat_map(|window| std::iter::once(window.frame()).chain(window.children().iter().copied()));
    rectangles.flat_map(move |rectangle| {
        let (across_from, across_to, first, second) = match side.axis() {
            Axis::Horizontal => (rectangle.top, rectangle.bottom, rectangle.left, rectangle.right),
            Axis::Vertical => (rectangle.left, rectangle.right, rectangle.top, rectangle.bottom),
        };
        let overlaps = across_from < to && from < across_to;
        overlaps.then_some([first, second]).into_iter().flatten()
    })
}

/// The content edge nearest `here` within `reach`: a boundary `at` (between
/// `at - 1` and `at`) whose two lines of pixels differ along at least half
/// the span, with the edge's own run.
fn content_line<Pixels: AsRef<[u8]>>(
    frame: &Frame<Pixels>,
    side: Side,
    here: i32,
    (from, to): (i32, i32),
    reach: i32,
) -> Option<(i32, Run)> {
    let length = to - from;
    if length <= 0 {
        return None;
    }
    let axis = side.axis();
    let point_at = |line: i32, along: i32| match axis {
        Axis::Horizontal => VirtualPoint { x: line, y: along },
        Axis::Vertical => VirtualPoint { x: along, y: line },
    };
    let splits = |at: i32| {
        let mut split = 0;
        let mut first = None;
        for (checked, along) in (from..to).enumerate() {
            let pair = (frame.pixel(point_at(at - 1, along)), frame.pixel(point_at(at, along)));
            if let (Some(before), Some(after)) = pair {
                if differs(before, after) {
                    split += 1;
                    first.get_or_insert(along);
                }
            }
            let left = length - checked as i32 - 1;
            if split * 2 >= length || (split + left) * 2 < length {
                break;
            }
        }
        (split * 2 >= length).then(|| edge_run(frame, axis, at, at - 1, first.unwrap_or(from)))
    };
    (0..=reach).flat_map(|distance| [here - distance, here + distance]).find_map(|at| splits(at).map(|run| (at, run)))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Catch, Side, SnappedSide, snap_area, snap_reach};
    use crate::screen_tools::edges::Run;
    use crate::screen_tools::session::frame_set::VirtualRect;
    use crate::screen_tools::snap::window_hits::HitWindow;
    use crate::screen_tools::test_support::{GREY, ORANGE, painted, solid};

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    #[test]
    fn the_reach_is_eight_dip_at_the_screen_s_own_scale() {
        assert_eq!((snap_reach(96), snap_reach(144), snap_reach(192)), (8, 12, 16));
    }

    #[test]
    fn a_side_near_a_content_edge_splitting_half_its_span_snaps_onto_it() {
        // An orange swatch from column 100 to 199, rows 100 to 199.
        let frame = painted((0, 0), (400, 400), 96, GREY, &[(area(100, 100, 200, 200), ORANGE)]);
        // A side running rows 80 to 280: the swatch splits 100 of its 200.
        let (snapped, sides) = snap_area(&frame, &[], area(95, 80, 300, 280), 8);
        assert_eq!(snapped.left, 100, "the left side moved onto the edge");
        let caught = SnappedSide { side: Side::Left, catch: Catch::Content(Run { start: 100, end: 199 }) };
        assert_eq!(sides, [caught], "the guide runs the edge's own length");
        // Rows 50 to 290: 100 of 240 split, under half.
        let (short, none) = snap_area(&frame, &[], area(95, 50, 300, 290), 8);
        assert_eq!((short.left, none.len()), (95, 0), "text and short edges never catch a side");
        let (far, _) = snap_area(&frame, &[], area(91, 80, 300, 280), 8);
        assert_eq!(far.left, 91, "nine pixels is out of reach");
    }

    #[test]
    fn a_frame_wins_a_tie_and_the_nearer_line_wins_otherwise() {
        let frame = painted((0, 0), (400, 400), 96, GREY, &[(area(100, 0, 400, 400), ORANGE)]);
        let tie = [HitWindow::new(1, area(110, 0, 300, 400), &[], true)];
        let (snapped, sides) = snap_area(&frame, &tie, area(105, 10, 250, 390), 8);
        assert_eq!((snapped.left, sides[0].catch), (110, Catch::Frame), "five to each: the frame wins");
        let nearer = [HitWindow::new(1, area(112, 0, 300, 400), &[], true)];
        let (snapped, sides) = snap_area(&frame, &nearer, area(105, 10, 250, 390), 8);
        assert_eq!(snapped.left, 100, "the content edge is nearer");
        assert!(matches!(sides[0].catch, Catch::Content(_)));
        let child = [HitWindow::new(1, area(0, 0, 400, 400), &[area(20, 30, 60, 70)], true)];
        let (snapped, _) = snap_area(&solid((0, 0), (400, 400), 96, GREY), &child, area(24, 34, 57, 66), 8);
        assert_eq!(snapped, area(20, 30, 60, 70), "a child rectangle's frame catches every side");
    }

    #[test]
    fn a_frame_away_from_the_side_s_span_is_not_a_line_for_it() {
        let windows = [HitWindow::new(1, area(103, 300, 300, 390), &[], true)];
        let (snapped, sides) = snap_area(&solid((0, 0), (400, 400), 96, GREY), &windows, area(100, 10, 250, 200), 8);
        assert_eq!((snapped, sides.len()), (area(100, 10, 250, 200), 0));
    }

    #[test]
    fn two_sides_that_would_meet_stay_where_they_were() {
        let windows = [HitWindow::new(1, area(50, 0, 300, 400), &[], true)];
        let (snapped, sides) = snap_area(&solid((0, 0), (400, 400), 96, GREY), &windows, area(46, 100, 53, 200), 8);
        assert_eq!((snapped.left, snapped.right), (46, 53));
        assert!(sides.iter().all(|found| matches!(found.side, Side::Top | Side::Bottom)));
    }
}
