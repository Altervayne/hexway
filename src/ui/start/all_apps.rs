//! All apps: every installed app, a letter's header before each run of names,
//! in place of the tiles (a swap, not a slide). Only the rows in view draw,
//! the wheel moves three rows a notch, and the letter grid jumps to a letter.
//! Typing from here searches; clearing the query comes back to the same
//! scroll, since nothing typed touches this state.

// -- Crate Imports --
use super::apps::{StartApp, section_letter};
use super::geometry::HEADER_HEIGHT;
use super::{Start, StartOutcome, Target};
use crate::render::LogicalRect;

pub(super) const SECTION_HEIGHT: f32 = 32.0;
pub(super) const ROW_HEIGHT: f32 = 40.0;
const WHEEL_ROWS: f32 = 3.0;
/// The letter grid: seven columns of 40 DIP cells, 4 apart, inside 12 of
/// padding, 24 below the list's top.
const LETTER_COLUMNS: usize = 7;
pub(super) const LETTER_CELL: f32 = 40.0;
const LETTER_GAP: f32 = 4.0;
const LETTER_PADDING: f32 = 12.0;
const LETTER_TOP: f32 = 24.0;
/// The letters the grid offers, in order.
pub(super) const LETTERS: &str = "#ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// All apps' state: how far it scrolls, whether the letter grid is open, and
/// the selected app.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct AllApps {
    pub(super) scroll: f32,
    pub(super) letters: bool,
    pub(super) selected: Option<usize>,
}

/// One line of the list: a letter's header, or an app by its index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AppLine {
    Header(char),
    App(usize),
}

impl AppLine {
    pub(super) fn height(self) -> f32 {
        match self {
            AppLine::Header(_) => SECTION_HEIGHT,
            AppLine::App(_) => ROW_HEIGHT,
        }
    }
}

/// The list's lines: each letter's header, then its apps.
pub(super) fn app_lines(apps: &[StartApp]) -> Vec<AppLine> {
    let mut lines = Vec::new();
    let mut current: Option<char> = None;
    for (index, app) in apps.iter().enumerate() {
        let letter = section_letter(&app.name);
        if current != Some(letter) {
            lines.push(AppLine::Header(letter));
            current = Some(letter);
        }
        lines.push(AppLine::App(index));
    }
    lines
}

/// The apps whose rows are in view.
pub(super) fn visible_app_rows(start: &Start) -> Vec<&StartApp> {
    start
        .app_line_places()
        .into_iter()
        .filter_map(|(line, _)| match line {
            AppLine::App(index) => start.apps.apps.get(index),
            AppLine::Header(_) => None,
        })
        .collect()
}

impl Start {
    /// The list's area: the grid column, below the header row, above the
    /// page bar.
    pub(super) fn all_apps_viewport(&self) -> LogicalRect {
        let geometry = self.geometry();
        LogicalRect {
            top: self.header_top() + HEADER_HEIGHT,
            bottom: geometry.bar.top,
            ..geometry.column
        }
    }

    /// The lines in view, each with its box in Start's DIPs.
    pub(super) fn app_line_places(&self) -> Vec<(AppLine, LogicalRect)> {
        let Some(view) = self.arrange.all_apps else {
            return Vec::new();
        };
        let viewport = self.all_apps_viewport();
        let mut top = viewport.top - view.scroll;
        let mut places = Vec::new();
        for line in app_lines(&self.apps.apps) {
            let bottom = top + line.height();
            if bottom > viewport.top && top < viewport.bottom {
                places.push((
                    line,
                    LogicalRect {
                        top,
                        bottom,
                        ..viewport
                    },
                ));
            }
            top = bottom;
        }
        places
    }

    fn all_apps_content_height(&self) -> f32 {
        app_lines(&self.apps.apps)
            .iter()
            .map(|line| line.height())
            .sum()
    }

    /// Show All apps, at the top, in place of the tiles.
    pub(super) fn open_all_apps(&mut self) -> StartOutcome {
        self.arrange.all_apps = Some(AllApps::default());
        self.arrange.folder = None;
        self.focus = None;
        self.hover = None;
        self.motion.page_changed_in_place();
        StartOutcome::redraw(true)
    }

    /// Back to the tiles.
    pub(super) fn close_all_apps(&mut self) -> StartOutcome {
        if self.arrange.all_apps.take().is_none() {
            return StartOutcome::unchanged();
        }
        self.focus = None;
        self.hover = None;
        self.motion.page_changed_in_place();
        StartOutcome::redraw(true)
    }

    /// Scroll the list by `delta` wheel units.
    pub(super) fn scroll_all_apps(&mut self, delta: i32) -> StartOutcome {
        let maximum = (self.all_apps_content_height() - self.all_apps_viewport().height()).max(0.0);
        let Some(view) = self.arrange.all_apps.as_mut() else {
            return StartOutcome::unchanged();
        };
        let notches = delta as f32 / 120.0;
        let scroll = (view.scroll - notches * WHEEL_ROWS * ROW_HEIGHT).clamp(0.0, maximum);
        let changed = scroll != view.scroll;
        view.scroll = scroll;
        StartOutcome::redraw(changed)
    }

    /// Move the selection by `step` apps, keeping it in view.
    pub(super) fn move_app_selection(&mut self, step: isize) -> StartOutcome {
        let count = self.apps.apps.len();
        let Some(view) = self.arrange.all_apps.as_mut() else {
            return StartOutcome::unchanged();
        };
        if count == 0 {
            return StartOutcome::unchanged();
        }
        let next = match view.selected {
            Some(current) => (current as isize + step).clamp(0, count as isize - 1) as usize,
            None => 0,
        };
        let changed = view.selected != Some(next);
        view.selected = Some(next);
        self.keep_app_in_view(next);
        StartOutcome::redraw(changed)
    }

    /// Scroll so the app at `index` is in view.
    fn keep_app_in_view(&mut self, index: usize) {
        let viewport = self.all_apps_viewport().height();
        let mut top = 0.0;
        for line in app_lines(&self.apps.apps) {
            if line == AppLine::App(index) {
                break;
            }
            top += line.height();
        }
        let maximum = (self.all_apps_content_height() - viewport).max(0.0);
        let Some(view) = self.arrange.all_apps.as_mut() else {
            return;
        };
        if top < view.scroll {
            view.scroll = top;
        } else if top + ROW_HEIGHT > view.scroll + viewport {
            view.scroll = top + ROW_HEIGHT - viewport;
        }
        view.scroll = view.scroll.clamp(0.0, maximum);
    }

    /// Jump to a letter's header, closing the letter grid.
    pub(super) fn jump_to_letter(&mut self, letter: char) -> StartOutcome {
        let mut top = 0.0;
        let mut found = None;
        for line in app_lines(&self.apps.apps) {
            if line == AppLine::Header(letter) {
                found = Some(top);
                break;
            }
            top += line.height();
        }
        let maximum = (self.all_apps_content_height() - self.all_apps_viewport().height()).max(0.0);
        let Some(view) = self.arrange.all_apps.as_mut() else {
            return StartOutcome::unchanged();
        };
        view.letters = false;
        if let Some(top) = found {
            view.scroll = top.min(maximum);
        }
        StartOutcome::redraw(true)
    }

    /// Whether some app files under `letter`.
    pub(super) fn has_letter(&self, letter: char) -> bool {
        self.apps
            .apps
            .iter()
            .any(|app| section_letter(&app.name) == letter)
    }

    /// The letter grid's plate and each letter's cell, in Start's DIPs.
    pub(super) fn letter_grid(&self) -> (LogicalRect, Vec<(char, LogicalRect)>) {
        let viewport = self.all_apps_viewport();
        let rows = LETTERS.chars().count().div_ceil(LETTER_COLUMNS);
        let width = LETTER_PADDING * 2.0
            + LETTER_COLUMNS as f32 * LETTER_CELL
            + (LETTER_COLUMNS - 1) as f32 * LETTER_GAP;
        let height =
            LETTER_PADDING * 2.0 + rows as f32 * LETTER_CELL + (rows - 1) as f32 * LETTER_GAP;
        let left = ((viewport.left + viewport.right - width) / 2.0).round();
        let top = viewport.top + LETTER_TOP;
        let plate = LogicalRect {
            left,
            top,
            right: left + width,
            bottom: top + height,
        };
        let cells = LETTERS
            .chars()
            .enumerate()
            .map(|(index, letter)| {
                let column = (index % LETTER_COLUMNS) as f32;
                let row = (index / LETTER_COLUMNS) as f32;
                let cell_left = left + LETTER_PADDING + column * (LETTER_CELL + LETTER_GAP);
                let cell_top = top + LETTER_PADDING + row * (LETTER_CELL + LETTER_GAP);
                (
                    letter,
                    LogicalRect {
                        left: cell_left,
                        top: cell_top,
                        right: cell_left + LETTER_CELL,
                        bottom: cell_top + LETTER_CELL,
                    },
                )
            })
            .collect();
        (plate, cells)
    }

    /// The selected app, while All apps shows.
    pub(super) fn selected_app(&self) -> Option<&StartApp> {
        let index = self.arrange.all_apps?.selected?;
        self.apps.apps.get(index)
    }

    /// Hover on a row moves the one selection the keys move too.
    pub(super) fn hover_app_row(&mut self) {
        if let (Some(Target::AppRow(index)), Some(view)) =
            (self.hover, self.arrange.all_apps.as_mut())
        {
            view.selected = Some(index);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AppLine, app_lines};
    use crate::ui::start::apps::StartApp;

    fn app(name: &str) -> StartApp {
        StartApp {
            name: name.to_owned(),
            parsing_name: name.to_owned(),
            link_target: None,
            module: None,
            is_new: false,
            jump_id: name.to_owned(),
        }
    }

    #[test]
    fn each_letter_heads_its_run_of_names() {
        let apps = [app("7-Zip"), app("Calculator"), app("Camera"), app("Paint")];
        assert_eq!(
            app_lines(&apps),
            [
                AppLine::Header('#'),
                AppLine::App(0),
                AppLine::Header('C'),
                AppLine::App(1),
                AppLine::App(2),
                AppLine::Header('P'),
                AppLine::App(3)
            ]
        );
    }
}
