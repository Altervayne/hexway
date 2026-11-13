//! Where the History panel puts things, pure: 360 wide, a header of 40, up to
//! seven rows of 56 with nothing under them, or an empty body of 200. A row
//! holds a 64 by 40 well 12 in from its left and 8 down, two lines of text
//! 12 right of the well, and hover actions of 28 at the right edge, 12 in.
//! A panel on a short screen shows the rows that fit and scrolls the rest.

// -- Crate Imports --
use crate::render::{LogicalRect, LogicalSize};

/// The panel's width, whatever the bar it opened from.
pub(super) const WIDTH: f32 = 360.0;
pub(super) const HEADER: f32 = 40.0;
pub(super) const ROW: f32 = 56.0;
/// The most rows the panel lists.
pub(super) const MOST_ROWS: usize = 7;
/// The empty body's height.
pub(super) const EMPTY: f32 = 200.0;
/// A row's side padding, and the plate's inset inside it.
pub(super) const PADDING: f32 = 12.0;
pub(super) const PLATE_INSET: f32 = 4.0;
/// The well's size.
pub(super) const WELL_WIDTH: f32 = 64.0;
pub(super) const WELL_HEIGHT: f32 = 40.0;
/// Where a row's text starts.
pub(super) const TEXT_LEFT: f32 = PADDING + WELL_WIDTH + PADDING;
/// A hover action's side.
pub(super) const ACTION: f32 = 28.0;
/// The link in the header: its height, its right inset, its padding across
/// and the room between its words and its chevron, and the chevron's side.
const LINK_HEIGHT: f32 = 28.0;
const LINK_INSET: f32 = 10.0;
const LINK_PADDING: f32 = 6.0;
pub(super) const LINK_GAP: f32 = 4.0;
pub(super) const CHEVRON: f32 = 12.0;
/// The scroll thumb's width and its inset from the panel's right edge.
const THUMB_WIDTH: f32 = 4.0;
const THUMB_INSET: f32 = 2.0;
const THUMB_LEAST: f32 = 24.0;

/// A rect from its left, top and size.
pub(super) fn rect(left: f32, top: f32, width: f32, height: f32) -> LogicalRect {
    LogicalRect { left, top, right: left + width, bottom: top + height }
}

/// The panel's size with `shown` rows, or its empty body.
pub(super) fn panel_size(shown: usize, empty: bool) -> LogicalSize {
    let body = if empty { EMPTY } else { ROW * shown as f32 };
    LogicalSize { width: WIDTH, height: HEADER + body }
}

/// How many of `total` rows a panel no taller than `most` shows: all of
/// them when they fit, at least one.
pub(super) fn rows_that_fit(most: f32, total: usize) -> usize {
    let room = ((most - HEADER) / ROW).floor().max(1.0) as usize;
    total.min(MOST_ROWS).min(room)
}

/// The parts of a row that spans `left..right` and starts at `top`, whatever
/// the surface it is on: its plate, its well, its two lines of text within
/// `right`, and its hover actions, the last at the right edge.
pub(super) fn row_plate(left: f32, right: f32, top: f32) -> LogicalRect {
    rect(left + PLATE_INSET, top, right - left - PLATE_INSET * 2.0, ROW)
}

pub(super) fn row_well(left: f32, top: f32) -> LogicalRect {
    rect(left + PADDING, top + 8.0, WELL_WIDTH, WELL_HEIGHT)
}

pub(super) fn row_lines(left: f32, top: f32, right: f32) -> (LogicalRect, LogicalRect) {
    let (first, second) = (top + 9.0, top + 31.0);
    (
        LogicalRect { left: left + TEXT_LEFT, top: first, right, bottom: first + 20.0 },
        LogicalRect { left: left + TEXT_LEFT, top: second, right, bottom: second + 16.0 },
    )
}

pub(super) fn row_action(right: f32, top: f32, index: usize, count: usize) -> LogicalRect {
    rect(right - PADDING - ACTION * (count - index) as f32, top + (ROW - ACTION) / 2.0, ACTION, ACTION)
}

/// Where a row's text ends: at the right edge, or before its `count` hover
/// actions and the gap ahead of them.
pub(super) fn row_text_right(right: f32, count: usize) -> f32 {
    if count == 0 { right - PADDING } else { right - PADDING - ACTION * count as f32 - PADDING }
}

/// The slot a point `y` down the panel falls in, among `shown` rows.
pub(super) fn slot_at(y: f32, shown: usize) -> Option<usize> {
    let slot = ((y - HEADER) / ROW).floor();
    (slot >= 0.0 && (slot as usize) < shown).then_some(slot as usize)
}

/// The `index`th of `count` hover actions of the row in `slot`, the last
/// at the right edge.
pub(super) fn action(slot: usize, index: usize, count: usize) -> LogicalRect {
    row_action(WIDTH, HEADER + ROW * slot as f32, index, count)
}

/// Where a row's text ends in the panel.
pub(super) fn text_right(count: usize) -> f32 {
    row_text_right(WIDTH, count)
}

/// The header's link, whose words are `words` wide.
pub(super) fn link(words: f32) -> LogicalRect {
    let width = LINK_PADDING * 2.0 + words + LINK_GAP + CHEVRON;
    rect(WIDTH - LINK_INSET - width, (HEADER - LINK_HEIGHT) / 2.0, width, LINK_HEIGHT)
}

/// The scroll thumb for `total` rows with `shown` in view from `first`; none
/// while they all show.
pub(super) fn thumb(total: usize, shown: usize, first: usize) -> Option<LogicalRect> {
    if total <= shown || shown == 0 {
        return None;
    }
    let track = ROW * shown as f32;
    let length = (track * shown as f32 / total as f32).max(THUMB_LEAST);
    let travel = track - length;
    let top = HEADER + travel * first as f32 / (total - shown) as f32;
    Some(rect(WIDTH - THUMB_INSET - THUMB_WIDTH, top, THUMB_WIDTH, length))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HEADER, ROW, WIDTH, action, link, panel_size, row_plate, row_well, rows_that_fit, slot_at, text_right, thumb};

    #[test]
    fn seven_rows_make_a_panel_of_four_hundred_and_thirty_two() {
        assert_eq!(panel_size(7, false).height, 432.0);
        assert_eq!(panel_size(7, false).height, HEADER + 7.0 * ROW);
        assert_eq!(panel_size(1, false).height, 96.0);
        assert_eq!((panel_size(0, true).width, panel_size(0, true).height), (360.0, 240.0));
    }

    #[test]
    fn a_short_work_area_shows_the_rows_that_fit_and_never_fewer_than_one() {
        assert_eq!(rows_that_fit(1000.0, 7), 7, "never more than seven");
        assert_eq!(rows_that_fit(1000.0, 3), 3, "only the rows there are");
        assert_eq!(rows_that_fit(432.0, 7), 7);
        assert_eq!(rows_that_fit(431.0, 7), 6, "a row that does not fit whole stays out");
        assert_eq!(rows_that_fit(250.0, 7), 3);
        assert_eq!(rows_that_fit(10.0, 7), 1);
        assert_eq!(rows_that_fit(500.0, 0), 0);
    }

    #[test]
    fn a_row_keeps_its_well_its_text_and_its_actions_inside_the_plate() {
        let plate = row_plate(0.0, WIDTH, HEADER + ROW);
        assert_eq!((plate.left, plate.top, plate.right, plate.bottom), (4.0, 96.0, 356.0, 152.0));
        let well = row_well(0.0, HEADER + ROW);
        assert_eq!((well.left, well.top, well.right, well.bottom), (12.0, 104.0, 76.0, 144.0));
        let last = action(1, 1, 2);
        assert_eq!((last.right, last.left), (348.0, 320.0), "the last action ends 12 in");
        assert_eq!(action(1, 0, 2).right, 320.0);
        assert_eq!(text_right(0), 348.0);
        assert_eq!(text_right(2), 348.0 - 56.0 - 12.0, "the text stops before the actions and their gap");
    }

    #[test]
    fn a_point_falls_in_the_row_under_it_and_none_in_the_header_or_past_the_last() {
        assert_eq!(slot_at(39.0, 7), None);
        assert_eq!(slot_at(40.0, 7), Some(0));
        assert_eq!(slot_at(95.9, 7), Some(0));
        assert_eq!(slot_at(96.0, 7), Some(1));
        assert_eq!(slot_at(40.0 + 3.0 * ROW, 3), None);
    }

    #[test]
    fn the_link_ends_ten_in_and_the_thumb_shows_only_while_rows_are_hidden() {
        let link = link(70.0);
        assert_eq!(link.right, WIDTH - 10.0);
        assert_eq!((link.top, link.bottom), (6.0, 34.0));
        assert_eq!(link.width(), 12.0 + 70.0 + 4.0 + 12.0);
        assert_eq!(thumb(7, 7, 0), None);
        let top = thumb(7, 3, 0).expect("rows hidden");
        let bottom = thumb(7, 3, 4).expect("rows hidden");
        assert_eq!(top.top, HEADER);
        assert!((bottom.bottom - (HEADER + 3.0 * ROW)).abs() < 0.01, "the thumb reaches the end when the last row shows");
        assert_eq!(top.right, WIDTH - 2.0);
    }
}
