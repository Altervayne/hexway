//! Dragging a tray icon: along the bar to reorder it, onto the chevron or
//! into the open overflow to hide it, and from the overflow back onto the
//! bar. Where a drag would land is worked out from where everything is now,
//! never from where it was when the drag began, since the overflow can open
//! and the cells move under it. A drop that would leave the icon where it is,
//! or lands on nothing, moves nothing: the icon goes home.

// -- Crate Imports --
use crate::config::TrayPlace;

/// A rect in screen pixels: left, top, right, bottom.
pub(crate) type ScreenBox = (i32, i32, i32, i32);

/// Where a dragged icon would land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DropAim {
    /// On the bar, at this place among the bar's other icons.
    Bar(usize),
    /// On the chevron: among the hidden icons, at their end.
    Chevron,
    /// In the open overflow, at this place among the other hidden icons.
    Hidden(usize),
    /// Nowhere the tray takes it.
    Nowhere,
}

/// Where everything a drag can land on is now, in screen pixels.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DragGround {
    /// The bar runs left to right, not top to bottom.
    pub(crate) horizontal: bool,
    /// The cells sit in rows on a side bar, read left to right then down.
    pub(crate) grid: bool,
    /// The tray's room on the bar: its cells and chevron, across the whole
    /// band and a little past its ends.
    pub(crate) tray: Option<ScreenBox>,
    /// The icons on the bar, in order.
    pub(crate) cells: Vec<(u64, ScreenBox)>,
    pub(crate) chevron: Option<ScreenBox>,
    /// The open overflow, and its hidden icons in order.
    pub(crate) face: Option<ScreenBox>,
    pub(crate) face_cells: Vec<(u64, ScreenBox)>,
}

fn contains((left, top, right, bottom): ScreenBox, (x, y): (i32, i32)) -> bool {
    x >= left && x < right && y >= top && y < bottom
}

fn centre((left, top, right, bottom): ScreenBox) -> (i32, i32) {
    ((left + right) / 2, (top + bottom) / 2)
}

/// Whether `cell` reads before `point` in rows: its bottom is above the
/// point, or it is on the point's row with its centre left of the point.
fn reads_before(cell: &ScreenBox, point: (i32, i32)) -> bool {
    let (x, _) = centre(*cell);
    cell.3 <= point.1 || (cell.1 <= point.1 && x < point.0)
}

/// Where `dragged`, held at `point`, would land on `ground`: the open
/// overflow first, since it floats over the bar's end, then the chevron, then
/// the tray's room on the bar.
pub(crate) fn aim(ground: &DragGround, dragged: u64, point: (i32, i32)) -> DropAim {
    if ground.face.is_some_and(|face| contains(face, point)) {
        let others = ground.face_cells.iter().filter(|(id, _)| *id != dragged);
        return DropAim::Hidden(others.filter(|(_, cell)| reads_before(cell, point)).count());
    }
    if ground.chevron.is_some_and(|chevron| contains(chevron, point)) {
        return DropAim::Chevron;
    }
    if ground.tray.is_some_and(|tray| contains(tray, point)) {
        let along = |(x, y): (i32, i32)| if ground.horizontal { x } else { y };
        let others = ground.cells.iter().filter(|(id, _)| *id != dragged);
        let before = |cell: &ScreenBox| if ground.grid { reads_before(cell, point) } else { along(centre(*cell)) < along(point) };
        return DropAim::Bar(others.filter(|(_, cell)| before(cell)).count());
    }
    DropAim::Nowhere
}

/// The move a drop at `aim` makes of the icon at `index` among the bar's
/// icons (`from_bar`) or the hidden ones: the place it goes to and where
/// among that place's other icons, the end when `None`; `None` when nothing
/// moves.
pub(crate) fn drop_move(aim: DropAim, (from_bar, index): (bool, usize)) -> Option<(TrayPlace, Option<usize>)> {
    match aim {
        DropAim::Bar(at) if from_bar && at == index => None,
        DropAim::Bar(at) => Some((TrayPlace::Bar, Some(at))),
        DropAim::Hidden(at) if !from_bar && at == index => None,
        DropAim::Hidden(at) => Some((TrayPlace::Hidden, Some(at))),
        DropAim::Chevron if from_bar => Some((TrayPlace::Hidden, None)),
        DropAim::Chevron | DropAim::Nowhere => None,
    }
}

/// The place among all of a place's icons, the dragged one included, a
/// drop at `at` among the others lands before; `dragged` is the dragged
/// icon's own place there, when it is one of them.
pub(crate) fn marker_slot(at: usize, dragged: Option<usize>) -> usize {
    match dragged {
        Some(own) if at >= own => at + 1,
        _ => at,
    }
}

/// Whether a press that went down at `from` and is now at `to` lifts its
/// icon: it moved `lift` pixels or more either way.
pub(crate) fn lifts(from: (i32, i32), to: (i32, i32), lift: i32) -> bool {
    (to.0 - from.0).abs() >= lift || (to.1 - from.1).abs() >= lift
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DragGround, DropAim, aim, drop_move, lifts, marker_slot};
    use crate::config::TrayPlace;

    /// A bottom bar's tray: a chevron at 1000, then icons 1, 2 and 3 in cells
    /// 32 wide from 1040, and the overflow above it when `open`, with the
    /// hidden icons 7, 8 and 9 in a row, then 10 on a second row.
    fn ground(open: bool) -> DragGround {
        let cell = |left: i32| (left, 1040, left + 32, 1080);
        let face_cell = |left: i32, top: i32| (left, top, left + 40, top + 40);
        DragGround {
            horizontal: true,
            grid: false,
            tray: Some((976, 1032, 1160, 1080)),
            cells: vec![(1, cell(1040)), (2, cell(1076)), (3, cell(1112))],
            chevron: Some((1000, 1040, 1032, 1080)),
            face: open.then_some((950, 800, 1138, 1020)),
            face_cells: vec![
                (7, face_cell(958, 808)),
                (8, face_cell(1002, 808)),
                (9, face_cell(1046, 808)),
                (10, face_cell(958, 852)),
            ],
        }
    }

    #[test]
    fn along_the_bar_the_icon_lands_between_its_neighbours_by_their_centres() {
        let ground = ground(false);
        assert_eq!(aim(&ground, 1, (1100, 1060)), DropAim::Bar(1), "past 2's centre, before 3's");
        assert_eq!(aim(&ground, 1, (1150, 1060)), DropAim::Bar(2), "past every other icon");
        assert_eq!(aim(&ground, 3, (1041, 1060)), DropAim::Bar(0), "before 1's centre");
        assert_eq!(aim(&ground, 3, (1150, 1060)), DropAim::Bar(2), "its own place: after both others");
        assert_eq!(aim(&ground, 2, (1092, 1035)), DropAim::Bar(1), "the band's edge still counts");
    }

    /// A Wide left bar's tray at 100 percent: 28 DIP plates on a 32 pitch from
    /// x 8, rows 28 tall from y 100, the cells 1 to 7 on the first row and 8 to
    /// 10 on the second, and the tray's room 24 past the rows.
    fn grid() -> DragGround {
        let cell = |index: i32| {
            let (left, top) = (8 + 32 * (index % 7), 100 + 28 * (index / 7));
            (index as u64 + 1, (left, top, left + 28, top + 28))
        };
        DragGround {
            horizontal: false,
            grid: true,
            tray: Some((0, 76, 240, 180)),
            cells: (0..10).map(cell).collect(),
            ..DragGround::default()
        }
    }

    #[test]
    fn on_a_grid_the_icon_lands_by_reading_order() {
        let ground = grid();
        let second_row = 100 + 28 + 10;
        assert_eq!(aim(&ground, 99, (13, second_row)), DropAim::Bar(7), "the left half of the second row's first cell");
        assert_eq!(aim(&ground, 99, (45, second_row)), DropAim::Bar(8), "the left half of its second cell");
        assert_eq!(aim(&ground, 99, (60, second_row)), DropAim::Bar(9), "past its centre");
        assert_eq!(aim(&ground, 99, (77, second_row)), DropAim::Bar(9), "the left half of its third cell");
    }

    #[test]
    fn a_row_boundary_has_one_drop_place() {
        let ground = grid();
        let last_of_first = (8 + 32 * 6 + 24, 100 + 10);
        let first_of_second = (8 + 4, 100 + 28 + 10);
        assert_eq!(aim(&ground, 99, last_of_first), DropAim::Bar(7), "the right half of the first row's last cell");
        assert_eq!(aim(&ground, 99, first_of_second), DropAim::Bar(7), "the left half of the next row's first");
    }

    #[test]
    fn on_a_grid_the_remainder_and_the_reach_past_the_rows_resolve_to_the_ends() {
        let ground = grid();
        assert_eq!(aim(&ground, 99, (200, 100 + 28 + 10)), DropAim::Bar(10), "the second row's empty remainder");
        assert_eq!(aim(&ground, 99, (100, 100 + 56 + 20)), DropAim::Bar(10), "below the last row, within reach");
        assert_eq!(aim(&ground, 99, (100, 100 - 20)), DropAim::Bar(0), "above the first row, within reach");
        assert_eq!(aim(&ground, 99, (100, 60)), DropAim::Nowhere, "past the reach");
        assert_eq!(aim(&ground, 3, (8 + 32 * 3 + 5, 100 + 10)), DropAim::Bar(2), "among the others only");
    }

    #[test]
    fn the_chevron_takes_it_and_anything_off_the_tray_is_nowhere() {
        let ground = ground(false);
        assert_eq!(aim(&ground, 1, (1010, 1060)), DropAim::Chevron);
        assert_eq!(aim(&ground, 1, (600, 1060)), DropAim::Nowhere, "the window list");
        assert_eq!(aim(&ground, 1, (1100, 700)), DropAim::Nowhere, "the desktop");
        assert_eq!(aim(&ground, 1, (1100, 900)), DropAim::Nowhere, "where the overflow would be, while closed");
    }

    #[test]
    fn the_open_overflow_takes_it_by_reading_order() {
        let ground = ground(true);
        assert_eq!(aim(&ground, 1, (960, 820)), DropAim::Hidden(0), "before 7");
        assert_eq!(aim(&ground, 1, (1030, 820)), DropAim::Hidden(2), "past 8's centre on the first row");
        assert_eq!(aim(&ground, 1, (1100, 820)), DropAim::Hidden(3), "the first row's end, before 10's row");
        assert_eq!(aim(&ground, 1, (1000, 870)), DropAim::Hidden(4), "past 10 on the second row");
        assert_eq!(aim(&ground, 8, (1100, 820)), DropAim::Hidden(2), "among the others only");
        assert_eq!(aim(&ground, 1, (1010, 1000)), DropAim::Hidden(4), "the overflow floats over the bar's end");
    }

    #[test]
    fn a_drop_moves_only_what_changes_place() {
        assert_eq!(drop_move(DropAim::Bar(1), (true, 1)), None, "where it was");
        assert_eq!(drop_move(DropAim::Bar(0), (true, 1)), Some((TrayPlace::Bar, Some(0))));
        assert_eq!(drop_move(DropAim::Bar(1), (false, 1)), Some((TrayPlace::Bar, Some(1))), "from the overflow");
        assert_eq!(drop_move(DropAim::Hidden(2), (false, 2)), None);
        assert_eq!(drop_move(DropAim::Hidden(2), (true, 2)), Some((TrayPlace::Hidden, Some(2))));
        assert_eq!(drop_move(DropAim::Chevron, (true, 0)), Some((TrayPlace::Hidden, None)), "to the end of the hidden icons");
        assert_eq!(drop_move(DropAim::Chevron, (false, 0)), None, "already hidden");
        assert_eq!(drop_move(DropAim::Nowhere, (true, 0)), None, "it goes home");
    }

    #[test]
    fn the_marker_stands_between_the_icons_the_drop_lands_between() {
        assert_eq!(marker_slot(0, Some(2)), 0, "before the first, ahead of the dragged one");
        assert_eq!(marker_slot(1, Some(2)), 1);
        assert_eq!(marker_slot(2, Some(1)), 3, "past the dragged one's own place");
        assert_eq!(marker_slot(3, Some(1)), 4, "after the last of four");
        assert_eq!(marker_slot(1, None), 1, "an icon from the other place");
    }

    #[test]
    fn a_press_lifts_its_icon_once_it_moved_the_lift_either_way() {
        assert!(!lifts((100, 100), (107, 93), 8));
        assert!(lifts((100, 100), (108, 100), 8));
        assert!(lifts((100, 100), (100, 92), 8));
        assert!(lifts((100, 100), (91, 100), 8));
    }
}
