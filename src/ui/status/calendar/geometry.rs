//! Where everything in the calendar panel sits, in DIPs from the panel's own
//! top left: the header (one line more per world clock), the month's title
//! and arrows, the weekday initials, six rows of days, and, when a calendar
//! file is set, the agenda's rule, day line, fixed viewport and foot. The
//! week numbers widen the panel by their column; nothing else changes its
//! size between months.

// -- Crate Imports --
use crate::render::LogicalRect;

pub(super) const WIDTH: f32 = 336.0;
pub(super) const WEEK_COLUMN: f32 = 28.0;
pub(super) const INSET: f32 = 14.0;
pub(super) const HEADER: f32 = 64.0;
pub(super) const WORLD_LINE: f32 = 20.0;
pub(super) const NAV: f32 = 40.0;
pub(super) const WEEKDAYS: f32 = 20.0;
pub(super) const CELL_WIDTH: f32 = 44.0;
pub(super) const CELL_HEIGHT: f32 = 40.0;
pub(super) const GRID: f32 = CELL_HEIGHT * 6.0;
pub(super) const ICON_BUTTON: f32 = 32.0;
/// A year cell's size and the gap between cells.
pub(super) const MONTH_WIDTH: f32 = 100.0;
pub(super) const MONTH_HEIGHT: f32 = 57.0;
pub(super) const MONTH_GAP: f32 = 4.0;
/// The agenda: the gap above its rule, the rule, the gap under it, the day
/// line, a row, and the foot.
const AGENDA_GAP: f32 = 8.0;
const RULE_GAP: f32 = 12.0;
pub(super) const DAY_LINE: f32 = 24.0;
pub(super) const ROW: f32 = 40.0;
pub(super) const FOOT: f32 = 32.0;
/// The viewport's rows: five, down to two on a short screen.
pub(super) const MOST_ROWS: usize = 5;
pub(super) const FEWEST_ROWS: usize = 2;

/// The panel's parts for one state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Geometry {
    pub(super) width: f32,
    /// Where the content starts and ends across.
    pub(super) left: f32,
    pub(super) right: f32,
    /// Where the grid's first column starts.
    pub(super) grid_left: f32,
    pub(super) world_lines: usize,
    pub(super) nav_top: f32,
    pub(super) grid_top: f32,
    /// The agenda's rule, day line and viewport, with a file set.
    pub(super) agenda: Option<AgendaGeometry>,
    pub(super) foot: LogicalRect,
    pub(super) height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct AgendaGeometry {
    pub(super) rule_top: f32,
    pub(super) day_line: LogicalRect,
    pub(super) viewport: LogicalRect,
}

impl Geometry {
    pub(super) fn new(week_numbers: bool, world_lines: usize, agenda: bool, rows: usize) -> Geometry {
        let width = WIDTH + if week_numbers { WEEK_COLUMN } else { 0.0 };
        let (left, right) = (INSET, width - INSET);
        let grid_left = left + if week_numbers { WEEK_COLUMN } else { 0.0 };
        let nav_top = HEADER + WORLD_LINE * world_lines as f32;
        let grid_top = nav_top + NAV + WEEKDAYS;
        let below = grid_top + GRID;
        let span = |top: f32, height: f32| LogicalRect {
            left,
            top,
            right,
            bottom: top + height,
        };
        let (agenda, foot_top) = if agenda {
            let rule_top = below + AGENDA_GAP;
            let day_top = rule_top + 1.0 + RULE_GAP;
            let viewport_top = day_top + DAY_LINE;
            let viewport = span(viewport_top, ROW * rows.clamp(FEWEST_ROWS, MOST_ROWS) as f32);
            let geometry = AgendaGeometry {
                rule_top,
                day_line: span(day_top, DAY_LINE),
                viewport,
            };
            (Some(geometry), viewport.bottom)
        } else {
            (None, below + AGENDA_GAP)
        };
        let foot = span(foot_top, FOOT);
        Geometry {
            width,
            left,
            right,
            grid_left,
            world_lines,
            nav_top,
            grid_top,
            agenda,
            foot,
            height: foot.bottom,
        }
    }

    /// The viewport rows that fit a panel no taller than `most`.
    pub(super) fn rows_within(week_numbers: bool, world_lines: usize, most: f32) -> usize {
        (FEWEST_ROWS..=MOST_ROWS)
            .rev()
            .find(|rows| Geometry::new(week_numbers, world_lines, true, *rows).height <= most)
            .unwrap_or(FEWEST_ROWS)
    }

    /// The header's date and time line.
    pub(super) fn header_line(&self) -> LogicalRect {
        LogicalRect {
            left: self.left,
            top: 12.0,
            right: self.right,
            bottom: 52.0,
        }
    }

    /// World clock `index`'s line.
    pub(super) fn world_line(&self, index: usize) -> LogicalRect {
        let top = 56.0 + WORLD_LINE * index as f32;
        LogicalRect {
            left: self.left,
            top,
            right: self.right,
            bottom: top + WORLD_LINE,
        }
    }

    /// The month title's button, over a title `title_width` wide.
    pub(super) fn title_button(&self, title_width: f32) -> LogicalRect {
        LogicalRect {
            left: self.left - 8.0,
            top: self.nav_top + 4.0,
            right: self.left + title_width + 8.0,
            bottom: self.nav_top + 36.0,
        }
    }

    /// The up and down arrows, right-aligned 4 apart.
    pub(super) fn arrow(&self, down: bool) -> LogicalRect {
        let right = if down { self.right } else { self.right - ICON_BUTTON - 4.0 };
        LogicalRect {
            left: right - ICON_BUTTON,
            top: self.nav_top + 4.0,
            right,
            bottom: self.nav_top + 4.0 + ICON_BUTTON,
        }
    }

    /// Day `index`'s cell, row by row.
    pub(super) fn cell(&self, index: usize) -> LogicalRect {
        let (row, column) = ((index / 7) as f32, (index % 7) as f32);
        let left = self.grid_left + column * CELL_WIDTH;
        let top = self.grid_top + row * CELL_HEIGHT;
        LogicalRect {
            left,
            top,
            right: left + CELL_WIDTH,
            bottom: top + CELL_HEIGHT,
        }
    }

    /// The weekday initial over column `column`.
    pub(super) fn weekday(&self, column: usize) -> LogicalRect {
        let left = self.grid_left + column as f32 * CELL_WIDTH;
        LogicalRect {
            left,
            top: self.nav_top + NAV,
            right: left + CELL_WIDTH,
            bottom: self.grid_top,
        }
    }

    /// Row `row`'s week number.
    pub(super) fn week_number(&self, row: usize) -> LogicalRect {
        let top = self.grid_top + row as f32 * CELL_HEIGHT;
        LogicalRect {
            left: self.left,
            top,
            right: self.left + WEEK_COLUMN,
            bottom: top + CELL_HEIGHT,
        }
    }

    /// Month `month`'s cell in the year view, January first.
    pub(super) fn month_cell(&self, month: u8) -> LogicalRect {
        let index = usize::from(month.clamp(1, 12) - 1);
        let (row, column) = ((index / 3) as f32, (index % 3) as f32);
        let left = self.grid_left + column * (MONTH_WIDTH + MONTH_GAP);
        let top = self.grid_top + row * (MONTH_HEIGHT + MONTH_GAP);
        LogicalRect {
            left,
            top,
            right: left + MONTH_WIDTH,
            bottom: top + MONTH_HEIGHT,
        }
    }

    /// The grid's whole area, where the wheel steps months.
    pub(super) fn grid_area(&self) -> LogicalRect {
        LogicalRect {
            left: self.left,
            top: self.nav_top,
            right: self.right,
            bottom: self.grid_top + GRID,
        }
    }
}

/// The 32 DIP plate inside a day's cell.
pub(super) fn day_plate(cell: LogicalRect) -> LogicalRect {
    LogicalRect {
        left: cell.left + 6.0,
        top: cell.top + 4.0,
        right: cell.left + 38.0,
        bottom: cell.top + 36.0,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FEWEST_ROWS, Geometry, MOST_ROWS};

    #[test]
    fn the_panel_keeps_its_size_for_a_state_and_fits_a_short_screen_by_rows() {
        let plain = Geometry::new(false, 0, false, MOST_ROWS);
        assert_eq!((plain.width, plain.height), (336.0, 404.0));
        let agenda = Geometry::new(false, 0, true, MOST_ROWS);
        assert_eq!(agenda.height, 641.0);
        let weeks = Geometry::new(true, 2, true, MOST_ROWS);
        assert_eq!((weeks.width, weeks.grid_left), (364.0, 42.0));
        assert_eq!(weeks.height, 681.0);
        assert_eq!(Geometry::rows_within(false, 0, 566.0), 3);
        assert_eq!(Geometry::rows_within(false, 0, 2000.0), MOST_ROWS);
        assert_eq!(Geometry::rows_within(false, 0, 100.0), FEWEST_ROWS);
        let last = agenda.cell(41);
        assert_eq!((last.right, last.bottom), (14.0 + 308.0, agenda.grid_top + 240.0));
        assert_eq!(agenda.month_cell(12).right, 14.0 + 308.0);
        assert_eq!(agenda.month_cell(12).bottom, agenda.grid_top + 240.0);
    }
}
