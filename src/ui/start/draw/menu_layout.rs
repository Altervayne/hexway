//! Where the rows of a context menu and of its cascade sit: each row's
//! height (36, a row with a note under its label 52, a jump list's heading
//! 28), wrapped into columns side by side when Start is too short for them,
//! so every row stays reachable and a column never opens with a gap. An
//! app's jump list well leads the menu and is never split: it stands in the
//! first column, 4 DIPs inside the plate's padding and round its rows, with
//! an 8 DIP gap after it in place of a separator; when the menu is too tall
//! for one column, Start's own rows wrap into the columns after it.

// -- Crate Imports --
use crate::jump::SectionHeights;
use crate::render::LogicalRect;
use crate::ui::start::edit::MenuRow;

pub(super) const PADDING: f32 = 4.0;
pub(super) const ROW: f32 = 36.0;
const LOCKED_ROW: f32 = 52.0;
/// A jump list's heading, its words in the lower 20.
pub(super) const CAPTION_ROW: f32 = 28.0;
const SEPARATOR: f32 = 9.0;
/// The well's inset inside the plate's padding and round its rows, and the
/// gap between it and Start's own rows.
pub(super) const WELL_INSET: f32 = 4.0;
const BLOCK_GAP: f32 = 8.0;

/// A jump list's rows in Start's menus, so its sections are fitted before
/// its rows are built: the well's padding is its inset above and below them.
pub(in crate::ui::start) const START_JUMP_HEIGHTS: SectionHeights =
    SectionHeights { row: ROW, heading: CAPTION_ROW, header: ROW, padding: WELL_INSET * 2.0 };

/// The most a menu's column may stand in a Start `height` tall.
pub(super) fn menu_room(height: f32) -> f32 {
    height - 16.0
}

/// The room a well has in a Start `height` tall: its column's, inside the
/// plate's padding.
pub(in crate::ui::start) fn well_room(height: f32) -> f32 {
    menu_room(height) - PADDING * 2.0
}

/// How many rows lead the menu in an app's well.
pub(super) fn well_len(rows: &[MenuRow]) -> usize {
    rows.iter().take_while(|row| row.well.is_some()).count()
}

/// Each row's gap above it and its height; `grown` adds to the one at that
/// place, as an open confirm does.
pub(super) fn row_heights(rows: &[MenuRow], grown: Option<(usize, f32)>) -> Vec<(f32, f32)> {
    rows.iter()
        .enumerate()
        .map(|(index, row)| {
            let mut height = match row.well {
                Some(crate::ui::start::edit::WellRow::Caption) => CAPTION_ROW,
                _ if row.note.is_some() => LOCKED_ROW,
                _ => ROW,
            };
            if let Some((_, extra)) = grown.filter(|(at, _)| *at == index) {
                height += extra;
            }
            let before = if row.separated && index > 0 { SEPARATOR } else { 0.0 };
            (before, height)
        })
        .collect()
}

/// How many rows each column holds so none is taller than `room`, and the
/// tallest column's height.
fn columns(heights: &[(f32, f32)], room: f32) -> (usize, f32) {
    let column_height = |column: &[(f32, f32)]| -> f32 {
        let gaps = column.iter().skip(1).map(|(before, _)| before).sum::<f32>();
        PADDING * 2.0 + gaps + column.iter().map(|(_, height)| height).sum::<f32>()
    };
    let tallest = |per_column: usize| heights.chunks(per_column).map(column_height).fold(0.0, f32::max);
    let mut per_column = heights.len().max(1);
    while per_column > 1 && tallest(per_column) > room {
        per_column = heights.len().div_ceil(heights.len().div_ceil(per_column) + 1);
    }
    (per_column, tallest(per_column))
}

/// The lengths of `count` rows in columns of `per_column`.
fn lengths(count: usize, per_column: usize) -> impl Iterator<Item = usize> {
    let per_column = per_column.max(1);
    (0..count).step_by(per_column).map(move |start| per_column.min(count - start))
}

/// How many rows each column holds and the tallest column's height, the
/// menu's first `well` rows its app's well: with the rest in one column when
/// all fit `room`, else alone in the first, the rest wrapping after it.
pub(super) fn menu_columns(heights: &[(f32, f32)], well: usize, room: f32) -> (Vec<usize>, f32) {
    if well == 0 {
        let (per_column, total) = columns(heights, room);
        return (lengths(heights.len(), per_column).collect(), total);
    }
    let own = &heights[well.min(heights.len())..];
    let well_height = PADDING * 2.0 + WELL_INSET * 2.0 + heights[..well].iter().map(|(_, height)| height).sum::<f32>();
    let own_height = own.iter().skip(1).map(|(before, _)| before).sum::<f32>() + own.iter().map(|(_, height)| height).sum::<f32>();
    let together = well_height + if own.is_empty() { 0.0 } else { BLOCK_GAP + own_height };
    if together <= room {
        return (vec![heights.len()], together);
    }
    // A cascade that is all well, a section's rest, wraps as Start's own
    // rows do, the well round all its columns.
    if own.is_empty() {
        let (per_column, total) = columns(heights, room - WELL_INSET * 2.0);
        return (lengths(heights.len(), per_column).collect(), total + WELL_INSET * 2.0);
    }
    let (per_column, own_total) = columns(own, room);
    let mut all = vec![well];
    all.extend(lengths(own.len(), per_column));
    (all, well_height.max(own_total))
}

/// Each row's box in a plate from `origin`, in columns of `lengths` rows
/// `width` apart; the first `well` rows sit in the app's well.
pub(super) fn menu_boxes(
    heights: &[(f32, f32)],
    (lengths, well): (&[usize], usize),
    origin: (f32, f32),
    width: f32,
) -> Vec<LogicalRect> {
    let mut boxes = Vec::with_capacity(heights.len());
    let mut first = 0;
    for (column, length) in lengths.iter().enumerate() {
        let column_left = origin.0 + column as f32 * width;
        let mut y = origin.1 + PADDING;
        for (index, (before, height)) in heights.iter().enumerate().skip(first).take(*length) {
            let in_well = index < well;
            y += match index {
                _ if index == first && in_well => WELL_INSET,
                _ if index == first => 0.0,
                _ if index == well => WELL_INSET + BLOCK_GAP,
                _ => *before,
            };
            let inset = if in_well { WELL_INSET } else { 0.0 };
            boxes.push(LogicalRect {
                left: column_left + PADDING + inset,
                top: y,
                right: column_left + width - PADDING - inset,
                bottom: y + height,
            });
            y += height;
        }
        first += length;
    }
    boxes
}

/// The well round the boxes of its first `well` rows, in every column they
/// take: 4 out from them. Beside a column of Start's own rows it runs down
/// to the foot of the tallest column, its rows staying where they are.
pub(super) fn well_rect(boxes: &[LogicalRect], well: usize) -> Option<LogicalRect> {
    let held = boxes.get(..well).filter(|held| !held.is_empty())?;
    let edge = |rows: &[LogicalRect], pick: fn(&LogicalRect) -> f32, fold: fn(f32, f32) -> f32| {
        rows.iter().map(pick).reduce(fold)
    };
    let right = edge(held, |rect| rect.right, f32::max)?;
    let beside = boxes[well..].iter().any(|rect| rect.left >= right);
    let own_foot = edge(held, |rect| rect.bottom, f32::max)? + WELL_INSET;
    let foot = match beside {
        true => own_foot.max(edge(boxes, |rect| rect.bottom, f32::max)?),
        false => own_foot,
    };
    Some(LogicalRect {
        left: edge(held, |rect| rect.left, f32::min)? - WELL_INSET,
        top: edge(held, |rect| rect.top, f32::min)? - WELL_INSET,
        right: right + WELL_INSET,
        bottom: foot,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{menu_boxes, menu_columns, well_rect};

    /// `well` rows of 36 then `own` rows of 36, Start's own first one
    /// separated as it is when it opens a menu.
    fn heights(well: usize, own: usize) -> Vec<(f32, f32)> {
        (0..well + own).map(|index| (if index > well { 9.0 } else { 0.0 }, 36.0)).collect()
    }

    #[test]
    fn the_well_leads_one_column_4_in_with_an_8_dip_gap_before_start_s_own_rows() {
        let rows = heights(3, 2);
        let (lengths, total) = menu_columns(&rows, 3, 1000.0);
        assert_eq!(lengths, [5], "one column when all fit");
        assert_eq!(total, 8.0 + 8.0 + 3.0 * 36.0 + 8.0 + 36.0 + 9.0 + 36.0);
        let boxes = menu_boxes(&rows, (&lengths, 3), (0.0, 0.0), 240.0);
        assert_eq!((boxes[0].left, boxes[0].top, boxes[0].right), (8.0, 8.0, 232.0), "4 inside the padding");
        assert_eq!((boxes[3].left, boxes[3].top), (4.0, 8.0 + 108.0 + 4.0 + 8.0), "4 out of the well, then the gap");
        let well = well_rect(&boxes, 3).expect("a well");
        assert_eq!((well.left, well.top, well.right, well.bottom), (4.0, 4.0, 236.0, 8.0 + 108.0 + 4.0));
        assert_eq!(boxes[4].top, boxes[3].bottom + 9.0, "Start's own rows keep their lines");
        assert_eq!(well_rect(&boxes, 0), None);
    }

    #[test]
    fn the_well_is_never_split_and_start_s_own_rows_wrap_after_it() {
        let rows = heights(4, 6);
        let room = 8.0 + 8.0 + 4.0 * 36.0;
        let (lengths, total) = menu_columns(&rows, 4, room);
        assert_eq!(lengths[0], 4, "the well alone in the first column");
        assert_eq!(lengths.iter().sum::<usize>(), 10);
        assert!(lengths[1..].iter().all(|length| *length < 6), "the rest wrap");
        assert!(total <= room);
        let boxes = menu_boxes(&rows, (&lengths, 4), (0.0, 0.0), 240.0);
        assert_eq!((boxes[4].left, boxes[4].top), (244.0, 4.0), "the next column opens at its top");
        let (plain, _) = menu_columns(&heights(0, 6), 0, 8.0 + 3.0 * 36.0 + 18.0);
        assert_eq!(plain.iter().sum::<usize>(), 6, "a menu without a well wraps as before");
    }

    #[test]
    fn a_well_beside_a_taller_column_of_start_s_rows_takes_its_full_height() {
        let rows = heights(2, 8);
        let (lengths, total) = menu_columns(&rows, 2, 200.0);
        assert_eq!(lengths, [2, 4, 4], "the well alone, Start's rows wrapping beside it");
        let boxes = menu_boxes(&rows, (&lengths, 2), (0.0, 0.0), 240.0);
        let well = well_rect(&boxes, 2).expect("a well");
        assert_eq!(well.bottom, total - 4.0, "down to the tallest column's foot, as far from the plate as its top");
        assert_eq!(well.top, 4.0);
        assert_eq!((boxes[0].top, boxes[1].bottom), (8.0, 80.0), "its rows stay where they are");
        let tall = heights(4, 6);
        let (lengths, total) = menu_columns(&tall, 4, 8.0 + 8.0 + 4.0 * 36.0);
        let boxes = menu_boxes(&tall, (&lengths, 4), (0.0, 0.0), 240.0);
        assert_eq!(well_rect(&boxes, 4).map(|well| well.bottom), Some(total - 4.0), "the taller well keeps its inset");
    }

    #[test]
    fn a_cascade_that_is_all_well_wraps_into_columns_the_well_round_them_all() {
        let rows = heights(10, 0);
        let room = 8.0 + 8.0 + 5.0 * 36.0;
        let (lengths, total) = menu_columns(&rows, 10, room);
        assert_eq!(lengths, [5, 5], "two columns of five");
        assert_eq!(total, room);
        let boxes = menu_boxes(&rows, (&lengths, 10), (0.0, 0.0), 200.0);
        assert_eq!((boxes[5].left, boxes[5].top), (208.0, 8.0), "the next column 4 inside the well too");
        let well = well_rect(&boxes, 10).expect("a well");
        assert_eq!((well.left, well.top, well.right, well.bottom), (4.0, 4.0, 396.0, room - 4.0));
        let (short, _) = menu_columns(&heights(3, 0), 3, room);
        assert_eq!(short, [3], "one column while it fits");
    }
}
