//! Where the hidden icons' face puts things, pure: a grid of 40 DIP cells
//! at a 44 pitch, five across inside 8 of padding, rows of 44, and a foot of
//! 36 with a rule 4 above its link. Opened from the keyboard, the face has a
//! filter line, then two sections, each with a 24 DIP header over its grid.
//! The face grows a row at a time until every icon shows; only past the room
//! its screen has do the rows scroll.

// -- Crate Imports --
use crate::render::{LogicalRect, LogicalSize};

/// The face's padding, a cell's side and pitch, the cells in a row, and the
/// width that holds them: the padding either side of a row, whose last cell
/// has no gap after it.
pub(super) const PADDING: f32 = 8.0;
pub(super) const CELL: f32 = 40.0;
pub(super) const PITCH: f32 = 44.0;
pub(super) const ACROSS: usize = 5;
pub(super) const WIDTH: f32 = PADDING * 2.0 + PITCH * ACROSS as f32 - (PITCH - CELL);
/// A section's header, the filter line, and the foot.
pub(super) const HEADER: f32 = 24.0;
pub(super) const FOOT: f32 = 36.0;

/// A rect from its left, top and size.
pub(super) fn rect(left: f32, top: f32, width: f32, height: f32) -> LogicalRect {
    LogicalRect { left, top, right: left + width, bottom: top + height }
}

/// One line of the face's content, top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// The filter, opened from the keyboard.
    Filter,
    /// A section's header: the icons on the bar, or the hidden ones.
    Header { hidden: bool },
    /// A row of cells: the first entry's index in its list, and how many.
    Cells { hidden: bool, first: usize, count: usize },
    /// Nothing to show: a line saying so.
    Empty,
}

impl Line {
    fn height(self) -> f32 {
        match self {
            Line::Filter | Line::Header { .. } => HEADER,
            Line::Cells { .. } | Line::Empty => PITCH,
        }
    }
}

/// The face's lines for `on_bar` and `hidden` icons shown, with sections
/// when opened from the keyboard.
pub(super) fn lines(on_bar: usize, hidden: usize, keyboard: bool) -> Vec<Line> {
    let rows = |hidden_list: bool, count: usize| {
        (0..count.div_ceil(ACROSS)).map(move |row| Line::Cells {
            hidden: hidden_list,
            first: row * ACROSS,
            count: (count - row * ACROSS).min(ACROSS),
        })
    };
    let mut lines = Vec::new();
    if keyboard {
        lines.push(Line::Filter);
        if on_bar > 0 {
            lines.push(Line::Header { hidden: false });
            lines.extend(rows(false, on_bar));
        }
        if hidden > 0 {
            lines.push(Line::Header { hidden: true });
            lines.extend(rows(true, hidden));
        }
    } else {
        lines.extend(rows(true, hidden));
    }
    if on_bar == 0 && hidden == 0 {
        lines.push(Line::Empty);
    }
    lines
}

/// The content's height when the lines from `first` show, at most
/// `most_rows` rows of cells among them.
pub(super) fn view_height(lines: &[Line], first: usize, most_rows: usize) -> f32 {
    let mut rows = 0;
    let mut height = 0.0;
    for line in lines.iter().skip(first) {
        if matches!(line, Line::Cells { .. }) {
            if rows == most_rows {
                break;
            }
            rows += 1;
        }
        height += line.height();
    }
    height
}

/// The most rows of cells that show at once in a panel no taller than
/// `most`: every row when they fit, never fewer than one.
pub(super) fn rows_that_fit(lines: &[Line], most: f32) -> usize {
    let rows = lines.iter().filter(|line| matches!(line, Line::Cells { .. })).count();
    let room = most - PADDING - FOOT;
    (1..=rows)
        .rev()
        .find(|rows| view_height(lines, 0, *rows) <= room)
        .unwrap_or(1)
}

/// The panel's size around content `content` tall.
pub(super) fn panel_size(content: f32) -> LogicalSize {
    LogicalSize { width: WIDTH, height: PADDING + content + FOOT }
}

/// Each line in view with its top, from the panel's own start.
pub(super) fn placed(lines: &[Line], first: usize, most_rows: usize) -> Vec<(Line, f32)> {
    let bottom = PADDING + view_height(lines, first, most_rows);
    let mut top = PADDING;
    let mut placed = Vec::new();
    for line in lines.iter().skip(first) {
        if top + line.height() > bottom + 0.5 {
            break;
        }
        placed.push((*line, top));
        top += line.height();
    }
    placed
}

/// The cell at `slot` across in a row at `top`.
pub(super) fn cell(slot: usize, top: f32) -> LogicalRect {
    rect(PADDING + PITCH * slot as f32, top + (PITCH - CELL) / 2.0, CELL, CELL)
}

/// The foot's link, under a face whose content is `content` tall.
pub(super) fn foot_link(content: f32) -> LogicalRect {
    rect(PADDING, PADDING + content + 8.0, WIDTH - PADDING * 2.0, FOOT - 8.0)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Line, WIDTH, cell, lines, panel_size, placed, rows_that_fit, view_height};

    /// The panel's height for `count` hidden icons in a panel no taller than
    /// `most`, from the first line.
    fn height_for(count: usize, most: f32) -> f32 {
        let lines = lines(0, count, false);
        panel_size(view_height(&lines, 0, rows_that_fit(&lines, most))).height
    }

    #[test]
    fn the_face_is_two_hundred_and_thirty_two_wide_and_grows_a_row_for_every_five_icons() {
        assert_eq!(WIDTH, 8.0 + 5.0 * 44.0 - 4.0 + 8.0);
        assert_eq!(WIDTH, 232.0);
        let tall = 1000.0;
        assert_eq!(height_for(3, tall), 8.0 + 44.0 + 36.0);
        assert_eq!(height_for(5, tall), 8.0 + 44.0 + 36.0, "a full row");
        assert_eq!(height_for(6, tall), 8.0 + 2.0 * 44.0 + 36.0);
        assert_eq!(height_for(20, tall), 8.0 + 4.0 * 44.0 + 36.0);
        assert_eq!(height_for(25, tall), 264.0, "a fifth row, no scrolling");
        assert_eq!(height_for(41, tall), 8.0 + 9.0 * 44.0 + 36.0);
        let sections = lines(5, 9, true);
        let fitting = rows_that_fit(&sections, tall);
        assert_eq!(fitting, 3, "every row of both sections");
        assert_eq!(view_height(&sections, 0, fitting), 24.0 * 3.0 + 3.0 * 44.0);
    }

    #[test]
    fn the_face_stops_at_its_screen_and_only_then_scrolls() {
        // Room for three rows of cells: 8 + 3 x 44 + 36 = 176.
        assert_eq!(height_for(25, 176.0), 176.0);
        assert_eq!(height_for(25, 175.0), 132.0, "a row that does not fit whole stays out");
        assert_eq!(height_for(25, 10.0), 8.0 + 44.0 + 36.0, "one row at the least");
        let twenty_five = lines(0, 25, false);
        let rows = rows_that_fit(&twenty_five, 176.0);
        assert_eq!(placed(&twenty_five, 1, rows).first().map(|(line, _)| *line), Some(Line::Cells { hidden: true, first: 5, count: 5 }));
        assert_eq!(placed(&twenty_five, 0, rows).len(), 3);
        assert_eq!(placed(&twenty_five, 0, rows_that_fit(&twenty_five, 1000.0)).len(), 5, "all of them with the room");
    }

    #[test]
    fn rows_hold_five_cells_at_a_forty_four_pitch() {
        let rows = lines(0, 7, false);
        assert_eq!(rows, [Line::Cells { hidden: true, first: 0, count: 5 }, Line::Cells { hidden: true, first: 5, count: 2 }]);
        let first = cell(0, 8.0);
        assert_eq!((first.left, first.top, first.right, first.bottom), (8.0, 10.0, 48.0, 50.0));
        assert_eq!(cell(4, 8.0).right, WIDTH - 8.0, "the last column ends 8 inside");
        assert_eq!(cell(4, 8.0).right, 224.0);
    }

    #[test]
    fn opened_from_the_keyboard_it_shows_a_filter_and_two_sections() {
        let sections = lines(2, 5, true);
        assert_eq!(
            sections,
            [
                Line::Filter,
                Line::Header { hidden: false },
                Line::Cells { hidden: false, first: 0, count: 2 },
                Line::Header { hidden: true },
                Line::Cells { hidden: true, first: 0, count: 5 },
            ]
        );
        assert_eq!(lines(0, 0, true), [Line::Filter, Line::Empty]);
        assert_eq!(lines(0, 0, false), [Line::Empty], "every icon on the bar: the face says so");
    }
}
