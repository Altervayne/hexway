//! Where the history window docks the detail sheet. From a window 838 wide
//! the sheet is a column beside the list, as the Colours view's is, while it
//! shows or two or more entries are selected, so a second Ctrl click never
//! moves the cells under the pointer. The grid counts its columns in what is
//! left of the main area, and no cell slides, as none is covered. A change
//! that docks or undocks the column, or that changes the columns, keeps the
//! entry the person is on (the selected one, else the first in view) at the
//! height it had on screen, so the list does not jump.

// -- Crate Imports --
use super::colours::dock_width;
use super::grid::{self, CELL_WIDTH};
use super::layout::{Frame, Line, Placed, place_lines, window_width};
use super::sheet::{SHEET_WIDTH, docks, sheet_rect};
use super::state::HistoryWindowState;
use crate::render::{LogicalRect, LogicalSize};

/// How the list was laid out before a change: whether the column was docked,
/// the columns of the grid, and the entry kept still with the height of its
/// line above the viewport's top.
#[derive(Clone, Copy, Debug)]
pub(super) struct Shape {
    docked: bool,
    columns: Option<usize>,
    anchor: Option<(u64, f32)>,
}

impl HistoryWindowState {
    /// Whether a window `window` wide docks the sheet's column now: it is
    /// wide enough, and a sheet shows or two or more entries are selected
    /// (and not put away). The Colours view has its own column.
    pub(in crate::ui) fn docked(&self, window: f32) -> bool {
        let selected = self.picks.selection.len() >= 2 && self.picks.dismissed.is_none();
        !self.colours_view() && docks(window) && (self.sheet_key().is_some() || selected)
    }

    /// The window's regions, with the column docked: the Colours view's, or
    /// the sheet's.
    pub(in crate::ui) fn frame(&self, size: LogicalSize, title: f32) -> Frame {
        let mut frame = Frame::of(size, title, self.cut().is_some());
        frame.not_added = self.not_added;
        let width = if self.colours_view() { Some(dock_width(frame.main.width())) } else { self.docked(size.width).then_some(SHEET_WIDTH) };
        frame.docked(width)
    }

    /// How many columns the list is laid out in, when it is a grid: what the
    /// list holds beside a docked column.
    pub(super) fn columns(&self) -> Option<usize> {
        let beside = if self.docked_now() { SHEET_WIDTH + 1.0 } else { 0.0 };
        self.is_grid_view().then(|| grid::columns(self.width - beside))
    }

    /// How far the grid's cells slide left, in a main area `main`, to come
    /// out from under the sheet when it lies over them: none when docked.
    pub(in crate::ui) fn pan(&self, main: LogicalRect) -> f32 {
        let (Some(_), Some(key)) = (self.columns(), self.sheet_key()) else {
            return 0.0;
        };
        if self.docked_now() {
            return 0.0;
        }
        // The cell the keys are on slides clear too, so its ring is never under the sheet.
        let Some(column) = [Some(key), self.cursor].into_iter().flatten().filter_map(|held| self.column_of(held)).max() else {
            return 0.0;
        };
        let left = grid::cell_left(0.0, column);
        grid::clear_pan((left, left + CELL_WIDTH), sheet_rect(main).left - main.left)
    }

    /// How the list is laid out now, with `held` the entry to keep still when
    /// it shows, else the one selected, else the first in view.
    pub(super) fn shape(&self, held: Option<u64>) -> Shape {
        let selected = self.picks.selection.single().or_else(|| self.cursor.filter(|key| self.picks.selection.contains(*key)));
        let scroll = self.scrolled(self.viewport.get());
        let first = self.placed.iter().find(|line| line.bottom() > scroll && !matches!(line.line, Line::Header(_))).and_then(|line| self.line_key(line));
        let anchor = [held, selected, first].into_iter().flatten().find_map(|key| Some((key, self.line_top(key)? - scroll)));
        Shape { docked: self.docked_now(), columns: self.columns(), anchor }
    }

    /// The list changed from `before`: the lines are laid out again when the
    /// columns changed, and a column docked or undocked, or columns changed,
    /// puts the anchor entry back at its height. Whether the column or the
    /// columns changed.
    pub(super) fn reflow(&mut self, before: Shape) -> bool {
        let (docked, columns) = (self.docked_now(), self.columns());
        if columns != before.columns {
            (self.placed, self.content) = place_lines(&self.sections, columns);
        }
        if docked == before.docked && columns == before.columns {
            return false;
        }
        let top = before.anchor.and_then(|(key, height)| Some((self.line_top(key)?, height)));
        if let Some((top, height)) = top {
            self.scroll = (top - height).clamp(0.0, self.farthest(self.viewport.get()));
        }
        true
    }

    /// Whether the column is docked at the window's width now.
    pub(in crate::ui) fn docked_now(&self) -> bool {
        self.docked(window_width(self.width))
    }

    /// Lay a grid's lines out again for the columns the picks left: a list
    /// that changed laid them out before it dropped the picks it no longer
    /// holds, which may have undocked the column.
    pub(super) fn settle_lines(&mut self) {
        if let Some(columns) = self.columns() {
            (self.placed, self.content) = place_lines(&self.sections, Some(columns));
        }
    }

    /// Whether the entries are laid out as cells in the view chosen.
    fn is_grid_view(&self) -> bool {
        self.view == grid::HistoryView::Grid && grid::has_grid(self.filter)
    }

    /// The top of the line that holds the entry under `key`, in the list's
    /// own coordinates.
    fn line_top(&self, key: u64) -> Option<f32> {
        Some(self.line_of(self.shown[self.cursor_index_of(key)?])?.top)
    }

    /// The key of the first entry of a line of the list.
    fn line_key(&self, line: &Placed) -> Option<u64> {
        let place = match line.line {
            Line::Row(place) => place,
            Line::Cells { section, first, .. } => *self.sections.get(section)?.items.get(first)?,
            Line::Header(_) => return None,
        };
        self.model.item(place).map(|item| item.row.key)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::render::LogicalSize;
    use crate::ui::module_history::colours::dock_width;
    use crate::ui::module_history::layout::Frame;
    use crate::ui::module_history::model::HistoryFilter;
    use crate::ui::module_history::sample_tests::{feed, many_shots, sample};
    use crate::ui::module_history::state::HistoryWindowState;
    use crate::ui::start::StartModifiers;
    use std::time::Instant;

    fn size(width: f32) -> LogicalSize {
        LogicalSize { width, height: 600.0 }
    }

    /// A state showing 60 screenshots as a grid in a window `window` wide.
    fn shots(window: f32) -> HistoryWindowState {
        let mut state = HistoryWindowState::new();
        state.set_feed(feed(many_shots(60)));
        state.select_filter(HistoryFilter::Screenshots);
        state.resized(window);
        state
    }

    fn click(state: &mut HistoryWindowState, key: u64, control: bool) {
        state.pick(key, StartModifiers { control, ..StartModifiers::default() }, Instant::now());
    }

    /// How far below the viewport's top the line of `key` starts.
    fn height_of(state: &HistoryWindowState, key: u64) -> f32 {
        state.line_top(key).expect("a line") - state.scroll
    }

    #[test]
    fn the_sheet_docks_from_a_window_838_wide_and_an_overlay_stays_under_that() {
        let mut state = shots(837.0);
        click(&mut state, 60, false);
        assert!(state.sheet_key().is_some());
        assert!(!state.docked(837.0) && state.docked(838.0));
        assert_eq!(state.frame(size(837.0), 40.0).dock, None, "the overlay leaves the frame whole");
        assert_eq!(state.frame(size(838.0), 40.0).dock.map(|dock| dock.width()), Some(280.0));
        assert!(state.dismiss_sheet() && !state.docked(880.0), "put away, nothing docks");
    }

    #[test]
    fn the_grid_counts_its_columns_in_what_the_column_leaves() {
        // Window width, columns while closed and while the sheet shows.
        for (window, closed, open) in [(838.0, 3, 2), (880.0, 3, 2), (1000.0, 4, 2), (1014.0, 4, 3), (1190.0, 5, 4), (1366.0, 6, 5)] {
            let mut state = shots(window);
            assert_eq!(state.columns(), Some(closed), "{window} closed");
            click(&mut state, 60, false);
            assert_eq!(state.columns(), Some(open), "{window} with the sheet");
            assert_eq!(state.placed.len(), 1 + 60_usize.div_ceil(open), "the lines follow the columns");
        }
        let mut under = shots(837.0);
        click(&mut under, 60, false);
        assert_eq!(under.columns(), Some(3), "an overlay recounts nothing");
    }

    #[test]
    fn the_strip_sits_beside_the_column_from_870_and_spans_the_main_area_under_it() {
        let mut state = shots(880.0);
        click(&mut state, 60, false);
        let beside = state.frame(size(870.0), 40.0);
        assert_eq!((beside.strip.right, beside.list.right), (beside.dock.expect("docked").left - 1.0, beside.strip.right));
        let under = state.frame(size(869.0), 40.0);
        assert_eq!(under.strip.right, under.main.right);
        assert_eq!(under.dock.expect("docked").top, under.strip.bottom + 1.0);
    }

    #[test]
    fn a_ctrl_click_keeps_the_column_docked_and_so_does_a_third_entry() {
        let mut state = shots(880.0);
        click(&mut state, 60, false);
        let before = (state.columns(), state.scroll);
        click(&mut state, 59, true);
        assert_eq!(state.selection_len(), 2);
        assert!(state.sheet_key().is_none() && state.docked(880.0), "two selected: no sheet, still docked");
        assert_eq!((state.columns(), state.scroll), before, "nothing moved");
        click(&mut state, 58, true);
        assert!(state.docked(880.0));
        click(&mut state, 59, true);
        click(&mut state, 58, true);
        assert!(state.sheet_key().is_some() && state.docked(880.0));
        assert!(state.select_none() && !state.docked(880.0));
    }

    #[test]
    fn opening_the_sheet_and_putting_it_away_keep_the_entry_at_the_height_it_had() {
        let mut state = shots(880.0);
        state.scroll_by(1000.0, 400.0);
        let key = state.shown_keys()[24];
        let height = height_of(&state, key);
        assert!((0.0..400.0).contains(&height), "the entry is in view at {height}");
        click(&mut state, key, false);
        assert_eq!(state.columns(), Some(2));
        assert_eq!(height_of(&state, key), height, "docked: the same height");
        assert!(state.scroll > 1000.0, "the line sits further down in two columns");
        assert!(state.escape());
        assert_eq!(state.columns(), Some(3));
        assert_eq!((height_of(&state, key), state.scroll), (height, 1000.0), "put away: back where it was");
    }

    #[test]
    fn the_top_stays_the_top_and_a_resize_across_838_keeps_the_selected_entry_at_its_height() {
        let mut state = shots(880.0);
        let first = state.shown_keys()[0];
        click(&mut state, first, false);
        assert_eq!(state.scroll, 0.0, "the top stays the top");
        assert!(state.escape());
        state.scroll_by(1000.0, 400.0);
        let seen = state.line_key(state.placed.iter().find(|line| line.bottom() > 1000.0 && line.top >= 24.0).expect("a line")).expect("a key");
        let height = height_of(&state, seen);
        click(&mut state, seen, false);
        state.resized(837.0);
        assert_eq!(state.columns(), Some(3), "narrower than 838 the sheet lies over the cells");
        assert!((height_of(&state, seen) - height).abs() < 0.01, "the same height after the sheet went over");
    }

    /// Whether the lines are the ones the columns now counted would lay out.
    fn lines_follow_the_columns(state: &HistoryWindowState) -> bool {
        let (placed, content) = crate::ui::module_history::layout::place_lines(&state.sections, state.columns());
        placed == state.placed && content == state.content
    }

    #[test]
    fn removing_two_selected_entries_undocks_the_column_and_the_lines_follow() {
        let mut state = shots(880.0);
        click(&mut state, 60, false);
        click(&mut state, 59, true);
        assert!(state.docked_now() && state.columns() == Some(2) && lines_follow_the_columns(&state));
        state.set_feed(feed(many_shots(60).into_iter().filter(|item| item.row.key < 59).collect()));
        assert!(!state.docked_now() && state.columns() == Some(3), "nothing selected: closed");
        assert!(lines_follow_the_columns(&state), "laid out for three columns, not the two it had when the list changed");
    }

    #[test]
    fn showing_one_alone_for_the_menu_docks_the_column_and_lays_the_lines_out_for_it() {
        let mut state = shots(880.0);
        state.show_alone(60);
        assert!(state.docked_now() && state.columns() == Some(2));
        assert!(lines_follow_the_columns(&state), "no third column left under the dock");
    }

    #[test]
    fn a_search_that_drops_the_selected_entry_undocks_the_column_and_the_lines_follow() {
        let mut state = shots(880.0);
        click(&mut state, 60, false);
        assert!(state.docked_now());
        state.edit_search(|edit| edit.insert("0001"));
        assert!(state.sheet_key().is_none() && !state.docked_now() && state.columns() == Some(3));
        assert!(lines_follow_the_columns(&state));
    }

    #[test]
    fn docking_at_the_end_of_the_list_and_undocking_bring_the_same_scroll_back() {
        let mut state = shots(880.0);
        state.scroll_by(100_000.0, 400.0);
        let end = state.scrolled(400.0);
        assert!(end > 0.0);
        let last = *state.shown_keys().last().expect("an entry");
        click(&mut state, last, false);
        assert!(state.docked_now() && state.scrolled(400.0) <= state.farthest(400.0));
        assert!(state.escape());
        assert_eq!(state.scrolled(400.0), end);
    }

    #[test]
    fn the_colours_view_keeps_its_own_column_at_640_and_880() {
        let mut state = HistoryWindowState::new();
        state.set_feed(feed(sample()));
        state.select_filter(HistoryFilter::Colours);
        for width in [640.0, 880.0] {
            let base = Frame::of(size(width), 40.0, false);
            let wanted = base.docked(Some(dock_width(base.main.width())));
            assert_eq!(state.frame(size(width), 40.0), wanted, "{width}");
            assert_eq!(wanted.dock.map(|dock| dock.width()), Some(if width == 640.0 { 246.0 } else { 280.0 }));
        }
        assert!(!state.docked(880.0), "the sheet's rule has no part in it");
    }
}
