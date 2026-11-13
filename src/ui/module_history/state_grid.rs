//! The cursor in the grid, where the arrows go in two dimensions: Left and
//! Right one cell along in reading order (`step_cursor`, as in a list), Up
//! and Down one line in the same column (the last cell of a shorter line),
//! across the day groups.

// -- Crate Imports --
use super::grid::{CELL_HEIGHT, CELL_INSET, LINE, cell_left, neighbour};
use super::layout::Frame;
use super::state::HistoryWindowState;
use crate::render::LogicalPoint;

/// How far in from its left a menu opened by a key is held.
const MENU_INDENT: f32 = 24.0;

impl HistoryWindowState {
    /// Move the cursor `down` lines (up when negative) in the grid, each in
    /// the same column, a step that has no cell to land on leaving it. From
    /// no cursor it goes to the first cell down, the last up. Whether it
    /// moved.
    pub(in crate::ui) fn step_lines(&mut self, down: isize, viewport: f32) -> bool {
        let Some(mut index) = self.cursor.and_then(|key| self.cursor_index_of(key)) else {
            return self.step_cursor(down, viewport);
        };
        let start = index;
        for _ in 0..down.unsigned_abs() {
            let toward = (0, down.signum());
            let landed = neighbour(&self.sections, &self.placed, self.shown[index], toward)
                .and_then(|place| self.shown.iter().position(|held| *held == place));
            match landed {
                Some(next) => index = next,
                None => break,
            }
        }
        index != start && self.cursor_to(index, viewport)
    }

    /// How many lines of cells fill a viewport `viewport` high, at least one.
    pub(in crate::ui) fn page_lines(viewport: f32) -> isize {
        ((viewport / LINE).floor() as isize).max(1)
    }

    /// Scroll the entry under the cursor into view in a viewport `viewport`
    /// high. Whether anything moved.
    pub(in crate::ui) fn reveal_cursor(&mut self, viewport: f32) -> bool {
        match self.cursor.and_then(|key| self.cursor_index_of(key)) {
            Some(index) => self.cursor_to(index, viewport),
            None => false,
        }
    }

    /// Where a menu opened on the entry under `key` is held in the window
    /// `frame` describes: 24 in from the left of its row or cell, 8 up from
    /// its foot, as the list is scrolled and the cells slid now.
    pub(in crate::ui) fn menu_anchor(&self, key: u64, frame: &Frame) -> Option<LogicalPoint> {
        let line = self.line_of(self.shown[self.cursor_index_of(key)?])?;
        let top = frame.list.top + line.top - self.scrolled(frame.list.height());
        let (left, foot) = match self.column_of(key).filter(|_| self.columns().is_some()) {
            Some(column) => (cell_left(frame.main.left, column) - self.pan(frame.main), top + CELL_INSET + CELL_HEIGHT),
            None => (frame.main.left, top + line.height),
        };
        Some(LogicalPoint { x: left + MENU_INDENT, y: foot - MENU_INDENT / 3.0 })
    }

    /// Whether the cursor is on the first row of a list, or the first line
    /// of a grid.
    pub(in crate::ui) fn cursor_on_top(&self) -> bool {
        if self.columns().is_none() {
            return self.cursor_on_first();
        }
        let from = self.cursor.and_then(|key| self.cursor_index_of(key)).map(|index| self.shown[index]);
        from.is_some_and(|place| neighbour(&self.sections, &self.placed, place, (0, -1)).is_none())
    }
}
