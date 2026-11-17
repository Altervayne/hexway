//! The pull on a placed area while it is adjusted, by the lines drawing snaps
//! to (`window_snap`). A dragged handle pulls only the sides it moves, each
//! onto the nearest line within reach. A whole area that moves is pulled by
//! one shift per axis, set by whichever of its two sides there is nearer a
//! line, so its size never changes. The pull is read from the unpulled
//! position each time, so an area dragged away from a line is free of it.

// -- Crate Imports --
use super::super::session::frame_set::{Frame, VirtualRect};
use super::window_hits::HitWindow;
use super::window_snap::{Side, SnappedSide, nearest_line, position, set};

/// One axis of a handle's drag: the sides `(low, high)` with the one named
/// by `moves` shifted by `by` and kept within `(least, most)`, ordered, and
/// which of `(first, second)` the moved one is. A moved side that passes the
/// fixed one swaps places with it.
fn along(
    moves: (bool, bool),
    (low, high): (i32, i32),
    by: i32,
    (least, most): (i32, i32),
    (first, second): (Side, Side),
) -> (i32, i32, Option<Side>) {
    let (moved, fixed) = match moves {
        (true, _) => (low + by, high),
        (_, true) => (high + by, low),
        _ => return (low, high, None),
    };
    let moved = moved.clamp(least, most);
    match moved < fixed {
        true => (moved, fixed, Some(first)),
        false => (fixed, moved, Some(second)),
    }
}

/// `area` with the sides a handle moves (`left`, `top`, `right`, `bottom`)
/// shifted by `by`, each kept on `screen`, and which of its sides moved.
pub(super) fn drag_sides(
    area: VirtualRect,
    [left, top, right, bottom]: [bool; 4],
    (across, down): (i32, i32),
    screen: VirtualRect,
) -> (VirtualRect, Vec<Side>) {
    let (first, second) = (Side::Left, Side::Right);
    let (low, high, moved_x) = along((left, right), (area.left, area.right), across, (screen.left, screen.right), (first, second));
    let (first, second) = (Side::Top, Side::Bottom);
    let (above, below, moved_y) = along((top, bottom), (area.top, area.bottom), down, (screen.top, screen.bottom), (first, second));
    (VirtualRect { left: low, top: above, right: high, bottom: below }, moved_x.into_iter().chain(moved_y).collect())
}

/// `area` with each of the `moving` sides pulled onto the nearest line within
/// `reach`, and the sides that caught. A side never crosses the one it faces:
/// where the pull would, the axis stays as it was.
pub(super) fn pull_sides<Pixels: AsRef<[u8]>>(
    frame: &Frame<Pixels>,
    windows: &[HitWindow],
    area: VirtualRect,
    (moving, reach): (&[Side], i32),
) -> (VirtualRect, Vec<SnappedSide>) {
    let mut pulled = area;
    let mut caught = Vec::new();
    for side in moving.iter().copied() {
        if let Some((at, catch)) = nearest_line(frame, windows, area, side, reach) {
            set(&mut pulled, side, at);
            caught.push(SnappedSide { side, catch });
        }
    }
    if pulled.left >= pulled.right {
        (pulled.left, pulled.right) = (area.left, area.right);
        caught.retain(|found| !matches!(found.side, Side::Left | Side::Right));
    }
    if pulled.top >= pulled.bottom {
        (pulled.top, pulled.bottom) = (area.top, area.bottom);
        caught.retain(|found| !matches!(found.side, Side::Top | Side::Bottom));
    }
    (pulled, caught)
}

/// The shift that puts a moved `area` on a line, across and down: on each
/// axis, whichever of its two sides is nearer a line within `reach` goes onto
/// it and the other follows, the left or top side winning a tie. No line in
/// reach on an axis shifts nothing there. With the side that caught on each.
pub(super) fn pull_move<Pixels: AsRef<[u8]>>(
    frame: &Frame<Pixels>,
    windows: &[HitWindow],
    area: VirtualRect,
    reach: i32,
) -> ((i32, i32), Vec<SnappedSide>) {
    let mut by = [0, 0];
    let mut caught = Vec::new();
    for (axis, sides) in [[Side::Left, Side::Right], [Side::Top, Side::Bottom]].into_iter().enumerate() {
        let lines = sides.into_iter().filter_map(|side| {
            let (at, catch) = nearest_line(frame, windows, area, side, reach)?;
            Some((at - position(area, side), SnappedSide { side, catch }))
        });
        if let Some((delta, found)) = lines.min_by_key(|(delta, _)| delta.abs()) {
            by[axis] = delta;
            caught.push(found);
        }
    }
    ((by[0], by[1]), caught)
}

/// The `caught` sides that still sit where the pull put them in `wanted`
/// once `placed` was kept on its screen and a pixel across: a side the clamps
/// moved lies off its line and keeps no guide.
pub(super) fn still_on(caught: Vec<SnappedSide>, wanted: VirtualRect, placed: VirtualRect) -> Vec<SnappedSide> {
    caught.into_iter().filter(|found| position(placed, found.side) == position(wanted, found.side)).collect()
}

/// `area` shifted by `across` and `down`.
pub(super) fn shifted(area: VirtualRect, (across, down): (i32, i32)) -> VirtualRect {
    VirtualRect { left: area.left + across, top: area.top + down, right: area.right + across, bottom: area.bottom + down }
}

/// `area` with each side kept within `screen`.
pub(super) fn kept_on(area: VirtualRect, screen: VirtualRect) -> VirtualRect {
    VirtualRect {
        left: area.left.clamp(screen.left, screen.right),
        top: area.top.clamp(screen.top, screen.bottom),
        right: area.right.clamp(screen.left, screen.right),
        bottom: area.bottom.clamp(screen.top, screen.bottom),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Side, drag_sides, kept_on, pull_move, pull_sides};
    use crate::screen_tools::session::frame_set::VirtualRect;
    use crate::screen_tools::snap::window_hits::HitWindow;
    use crate::screen_tools::snap::window_snap::Catch;
    use crate::screen_tools::test_support::{GREY, solid};

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    /// One window from column 150 to 450 and row 20 to 450.
    fn window() -> [HitWindow; 1] {
        [HitWindow::new(1, area(150, 20, 450, 450), &[], true)]
    }

    #[test]
    fn a_handle_moves_only_its_sides_and_a_side_dragged_past_the_other_swaps_with_it() {
        let screen = area(0, 0, 600, 500);
        let held = area(100, 100, 300, 200);
        let (edge, sides) = drag_sides(held, [false, false, true, false], (50, 30), screen);
        assert_eq!((edge, sides), (area(100, 100, 350, 200), vec![Side::Right]), "an edge handle has one axis");
        let (corner, sides) = drag_sides(held, [true, true, false, false], (20, 10), screen);
        assert_eq!((corner, sides), (area(120, 110, 300, 200), vec![Side::Left, Side::Top]));
        let (past, sides) = drag_sides(held, [true, false, false, false], (250, 0), screen);
        assert_eq!((past, sides), (area(300, 100, 350, 200), vec![Side::Right]), "the left side went past the right one");
        let (kept, _) = drag_sides(held, [false, false, true, true], (900, 900), screen);
        assert_eq!(kept, area(100, 100, 600, 500), "kept on its screen");
    }

    #[test]
    fn only_the_moving_sides_are_pulled_and_the_others_stay_even_beside_a_line() {
        let frame = solid((0, 0), (600, 500), 96, GREY);
        let windows = window();
        // The left side is four from the window's, the right side three from the other.
        let held = area(146, 100, 447, 200);
        let (pulled, caught) = pull_sides(&frame, &windows, held, (&[Side::Right], 8));
        assert_eq!(pulled, area(146, 100, 450, 200));
        assert_eq!(caught.iter().map(|found| (found.side, found.catch)).collect::<Vec<_>>(), [(Side::Right, Catch::Frame)]);
        let (corner, caught) = pull_sides(&frame, &windows, area(146, 100, 447, 447), (&[Side::Right, Side::Bottom], 8));
        assert_eq!(corner, area(146, 100, 450, 450));
        assert_eq!(caught.len(), 2);
        let (far, none) = pull_sides(&frame, &windows, area(146, 100, 440, 200), (&[Side::Right], 8));
        assert_eq!((far, none.len()), (area(146, 100, 440, 200), 0), "ten away is out of reach");
    }

    #[test]
    fn a_pulled_side_never_crosses_the_one_it_faces() {
        let frame = solid((0, 0), (600, 500), 96, GREY);
        let windows = [HitWindow::new(1, area(160, 20, 300, 450), &[], true)];
        let (pulled, caught) = pull_sides(&frame, &windows, area(153, 100, 158, 200), (&[Side::Left], 8));
        assert_eq!((pulled, caught.len()), (area(153, 100, 158, 200), 0), "a pull onto 160 would pass the right side");
    }

    #[test]
    fn a_moved_area_shifts_by_the_nearer_side_s_delta_on_each_axis_and_keeps_its_size() {
        let frame = solid((0, 0), (600, 500), 96, GREY);
        let windows = window();
        let (by, caught) = pull_move(&frame, &windows, area(148, 100, 302, 200), 8);
        assert_eq!((by, caught.len()), ((2, 0), 1), "the left side is two from 150: the whole area shifts two");
        let (by, caught) = pull_move(&frame, &windows, area(293, 100, 447, 200), 8);
        assert_eq!((by, caught[0].side), ((3, 0), Side::Right), "the right side is nearer a line than the left");
        let (by, _) = pull_move(&frame, &windows, area(144, 100, 447, 200), 8);
        assert_eq!(by.0, 3, "six from the left line, three from the right: the nearer one");
        let (by, caught) = pull_move(&frame, &windows, area(250, 24, 300, 90), 8);
        assert_eq!((by, caught[0].side), ((0, -4), Side::Top), "an axis is pulled apart from the other");
        let (by, caught) = pull_move(&frame, &windows, area(250, 100, 300, 200), 8);
        assert_eq!((by, caught.len()), ((0, 0), 0), "no line in reach shifts nothing");
    }

    #[test]
    fn a_tie_between_a_moved_area_s_sides_goes_to_the_left_or_top_one() {
        let frame = solid((0, 0), (600, 500), 96, GREY);
        let windows = [HitWindow::new(1, area(100, 0, 306, 500), &[], true)];
        let (by, caught) = pull_move(&frame, &windows, area(104, 100, 302, 200), 8);
        assert_eq!((by.0, caught[0].side), (-4, Side::Left), "four from each: the left side");
    }

    #[test]
    fn kept_on_clamps_every_side_to_the_screen() {
        assert_eq!(kept_on(area(-5, -5, 700, 600), area(0, 0, 600, 500)), area(0, 0, 600, 500));
    }
}
