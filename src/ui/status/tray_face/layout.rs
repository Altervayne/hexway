//! Where the hidden icons' face puts things, pure: a grid of 40 DIP cells
//! at a 44 pitch, four across inside 8 of padding, rows of 44, and a foot of
//! 36 with a rule 4 above its link. Opened from the keyboard, the face has a
//! filter line, then two sections, each with a 24 DIP header over its grid.
//! At most four rows of cells show at once; the rest scroll.

// -- Crate Imports --
use crate::render::{LogicalRect, LogicalSize};

/// The face's width, its padding, a cell's side and pitch, and the cells in
/// a row.
pub(super) const WIDTH: f32 = 188.0;
pub(super) const PADDING: f32 = 8.0;
pub(super) const CELL: f32 = 40.0;
pub(super) const PITCH: f32 = 44.0;
pub(super) const ACROSS: usize = 4;
/// A section's header, the filter line, and the foot.
pub(super) const HEADER: f32 = 24.0;
pub(super) const FOOT: f32 = 36.0;
/// The most rows of cells in view at once.
pub(super) const MOST_ROWS: usize = 4;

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
/// `MOST_ROWS` rows of cells among them.
pub(super) fn view_height(lines: &[Line], first: usize) -> f32 {
    let mut rows = 0;
    let mut height = 0.0;
    for line in lines.iter().skip(first) {
        if matches!(line, Line::Cells { .. }) {
            if rows == MOST_ROWS {
                break;
            }
            rows += 1;
        }
        height += line.height();
    }
    height
}

/// The panel's size for `lines` from `first`.
pub(super) fn panel_size(lines: &[Line], first: usize) -> LogicalSize {
    LogicalSize { width: WIDTH, height: PADDING + view_height(lines, first) + FOOT }
}

/// Each line in view with its top, from the panel's own start.
pub(super) fn placed(lines: &[Line], first: usize) -> Vec<(Line, f32)> {
    let bottom = PADDING + view_height(lines, first);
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
    use super::{Line, WIDTH, cell, lines, panel_size, placed};

    #[test]
    fn the_face_is_a_hundred_and_eighty_eight_wide_and_four_rows_make_two_hundred_and_twenty() {
        assert_eq!(WIDTH, 8.0 + 4.0 * 44.0 - 4.0 + 8.0);
        let sixteen = lines(0, 16, false);
        assert_eq!(panel_size(&sixteen, 0).height, 220.0);
        assert_eq!(panel_size(&lines(0, 3, false), 0).height, 8.0 + 44.0 + 36.0);
        let twenty = lines(0, 20, false);
        assert_eq!(panel_size(&twenty, 0).height, 220.0, "past four rows the grid scrolls");
        assert_eq!(placed(&twenty, 1).first().map(|(line, _)| *line), Some(Line::Cells { hidden: true, first: 4, count: 4 }));
    }

    #[test]
    fn rows_hold_four_cells_at_a_forty_four_pitch() {
        let rows = lines(0, 6, false);
        assert_eq!(rows, [Line::Cells { hidden: true, first: 0, count: 4 }, Line::Cells { hidden: true, first: 4, count: 2 }]);
        let first = cell(0, 8.0);
        assert_eq!((first.left, first.top, first.right, first.bottom), (8.0, 10.0, 48.0, 50.0));
        assert_eq!(cell(3, 8.0).right, 180.0, "the last column ends 8 inside");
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
                Line::Cells { hidden: true, first: 0, count: 4 },
                Line::Cells { hidden: true, first: 4, count: 1 },
            ]
        );
        assert_eq!(lines(0, 0, true), [Line::Filter, Line::Empty]);
        assert_eq!(lines(0, 0, false), [Line::Empty], "every icon on the bar: the face says so");
    }
}
