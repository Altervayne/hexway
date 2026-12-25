//! The History panel: a face of the status window, opened by the History
//! element, listing the latest entries of the modules' history, newest first:
//! a header with "Recent" and a link that opens the history window, then up
//! to seven rows of 56 with a 64 by 40 well, two lines of text and, while the
//! pointer or the keyboard is on a row, its actions at the right. A click or
//! Enter does the row's main act (open a file, copy a colour or a measure);
//! Copy keeps the panel open and the row says "Copied" for a moment, while
//! Open and Show in folder close it. On a screen with room for fewer rows
//! the panel shows the ones that fit and the wheel and the arrows scroll the
//! rest. With nothing in the history it says so and names the capture key.
//! The panel holds no entry, only rows to show, each under the application's
//! key for it.

// Submodules.
#[cfg(test)]
mod copy_budget_tests;
mod draw;
mod draw_row;
#[cfg(test)]
mod focus_tests;
mod input;
#[cfg(test)]
mod input_tests;
mod layout;
mod rows;

pub use rows::{
    DetailInk, DetailMark, HistoryFeed, HistoryRow, RowAct, RowAction, RowDetail, RowThumb, Well,
};
pub(in crate::ui) use draw_row::{RowBoxes, RowLook, draw_badge, draw_history_row, draw_length, glyph_finish};
pub(in crate::ui) use rows::middle_trimmed;

// -- Crate Imports --
use super::chrome::PanelFrame;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::{DpiScale, LogicalPoint, LogicalRect, LogicalSize, TextStyle};
use crate::ui::controls::wrap;
use crate::ui::copy::{HISTORY_OPEN_WINDOW, HISTORY_PRESS_CHORD, HISTORY_PRESS_KEY};
use layout::{MOST_ROWS, TEXT_LEFT, panel_size, rows_that_fit, text_right};

/// How many ticks of the clock a row says "Copied".
const COPIED_TICKS: u8 = 2;
/// The empty panel's second line wraps within this width, in at most this
/// many lines.
const HINT_WIDTH: f32 = 280.0;
const HINT_LINES: usize = 2;

/// What the pointer can land on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    /// The header's link.
    Link,
    /// A row, by its place in the list.
    Row(usize),
    /// An enabled action of a row.
    Action(usize, usize),
    /// An action that cannot be done now: it hovers its row and does nothing.
    Dead(usize),
}

/// The panel's state.
pub struct HistoryPanel {
    feed: HistoryFeed,
    /// The first row in view.
    first_row: usize,
    /// The most rows the screen has room for.
    most_rows: usize,
    /// The row the keys act on, which the pointer moves too.
    focus: Option<usize>,
    /// A key moved the focus: its ring shows.
    ring: bool,
    hovered: Option<Target>,
    pressed: Option<Target>,
    /// The row that says how its copy went, by key, the ticks it has left
    /// and whether the copy failed.
    copied: Option<(u64, u8, bool)>,
    /// A key put the ring on the header's link.
    link_focus: bool,
    /// The panel opened from the keyboard: the first row takes the ring once
    /// there is one.
    first_wanted: bool,
    wheel_rest: i32,
    /// The words that size their own boxes, measured once per feed: the
    /// link's words, each title cut for a resting row and a row with its
    /// actions, and the empty panel's second line.
    fitted: bool,
    link_words: f32,
    titles: Vec<(String, String)>,
    hint: Vec<String>,
    catalog: &'static Catalog,
    style: BarStyle,
    frame: PanelFrame,
}

impl HistoryPanel {
    /// A panel listing `feed`.
    pub fn new(feed: HistoryFeed, catalog: &'static Catalog, style: BarStyle) -> HistoryPanel {
        HistoryPanel {
            feed,
            first_row: 0,
            most_rows: MOST_ROWS,
            focus: None,
            ring: false,
            hovered: None,
            pressed: None,
            copied: None,
            link_focus: false,
            first_wanted: false,
            wheel_rest: 0,
            fitted: false,
            link_words: 0.0,
            titles: Vec::new(),
            hint: Vec::new(),
            catalog,
            style,
            frame: PanelFrame::default(),
        }
    }

    /// Take a new list. The focus stays on its row when the list still has
    /// it. Returns whether anything the panel shows changed.
    pub fn set_feed(&mut self, feed: HistoryFeed) -> bool {
        if feed == self.feed {
            return false;
        }
        let before = std::mem::replace(&mut self.feed, feed);
        let focused = self.focus.and_then(|index| before.rows.get(index)).map(|row| row.key);
        self.focus = focused.and_then(|key| self.feed.rows.iter().position(|row| row.key == key));
        self.copied = self.copied.filter(|(key, ..)| self.feed.rows.iter().any(|row| row.key == *key));
        // The pointer stays on what it was on while that is still there.
        let key_at = |feed: &HistoryFeed, index: usize| feed.rows.get(index).map(|row| row.key);
        let still_there = |target: Option<Target>| {
            target.filter(|target| match *target {
                Target::Link => true,
                Target::Row(index) | Target::Dead(index) => key_at(&before, index) == key_at(&self.feed, index),
                Target::Action(index, position) => {
                    key_at(&before, index) == key_at(&self.feed, index)
                        && self.feed.rows.get(index).is_some_and(|row| position < row.actions.len())
                }
            })
        };
        let (hovered, pressed) = (still_there(self.hovered), still_there(self.pressed));
        self.hovered = hovered;
        self.pressed = pressed;
        self.fitted = false;
        self.first_row = self.first_row.min(self.feed.rows.len().saturating_sub(self.shown().max(1)));
        self.take_first_row();
        true
    }

    /// The device pixels a row's picture is decoded for: the well inside its
    /// one pixel frame.
    pub fn picture_pixels(scale: DpiScale) -> (u32, u32) {
        let side = |dips: f32| scale.logical_to_physical(dips).max(3) as u32 - 2;
        (side(layout::WELL_WIDTH), side(layout::WELL_HEIGHT))
    }

    /// The moment moves on: the "Copied" on a row runs down. Returns whether
    /// the panel changed.
    pub fn tick(&mut self) -> bool {
        match self.copied {
            Some((key, ticks, failed)) if ticks > 1 => {
                self.copied = Some((key, ticks - 1, failed));
                false
            }
            Some(_) => {
                self.copied = None;
                true
            }
            None => false,
        }
    }

    /// A copy of the row under `key` that took time came to its end: the row
    /// says it was copied, or that it was not. Returns whether the panel
    /// lists the row.
    pub fn set_copied(&mut self, key: u64, failed: bool) -> bool {
        let listed = self.feed.rows.iter().any(|row| row.key == key);
        if listed {
            self.copied = Some((key, COPIED_TICKS, failed));
        }
        listed
    }

    pub fn frame(&self) -> PanelFrame {
        self.frame.clone()
    }

    pub fn set_frame(&mut self, frame: PanelFrame) {
        self.frame = frame;
    }

    /// Show every row a panel no taller than `most` holds, up to seven.
    pub fn fit_height(&mut self, most: f32) {
        let most = most - self.frame.margins_across();
        self.most_rows = rows_that_fit(most, self.feed.rows.len()).max(1);
        self.first_row = self.first_row.min(self.feed.rows.len().saturating_sub(self.shown().max(1)));
    }

    /// Measure the words that size their own boxes.
    pub fn fit_text(&mut self, measure: &dyn Fn(&str, TextStyle) -> f32) {
        if self.fitted {
            return;
        }
        self.fitted = true;
        let title = |text: &str| measure(text, TextStyle::BodyStrong);
        let room = |actions: usize| text_right(actions) - TEXT_LEFT;
        self.titles = self
            .feed
            .rows
            .iter()
            .map(|row| {
                let resting = middle_trimmed(&row.title, room(0), &title);
                (resting, middle_trimmed(&row.title, room(row.actions.len()), &title))
            })
            .collect();
        self.link_words = measure(self.catalog.text(HISTORY_OPEN_WINDOW), TextStyle::Caption);
        let hint = match &self.feed.capture_key {
            Some(key) => self.catalog.fill(HISTORY_PRESS_CHORD, [key.as_str()]),
            None => self.catalog.text(HISTORY_PRESS_KEY).to_owned(),
        };
        let caption = |text: &str| measure(text, TextStyle::Caption);
        self.hint = wrap(&caption, &hint, HINT_WIDTH).into_iter().take(HINT_LINES).collect();
    }

    /// The window's size.
    pub fn size(&self) -> LogicalSize {
        self.frame.window_size(self.panel_size())
    }

    fn panel_size(&self) -> LogicalSize {
        panel_size(self.shown(), self.feed.rows.is_empty())
    }

    /// The rows in view.
    fn shown(&self) -> usize {
        self.feed.rows.len().min(self.most_rows)
    }

    /// Where the panel starts in its window.
    fn origin(&self) -> LogicalPoint {
        let panel = self.frame.panel_rect(self.panel_size());
        LogicalPoint { x: panel.left, y: panel.top }
    }

    /// Whether the row at `index` shows its actions: the pointer is on it,
    /// or a key put the focus there.
    fn hot(&self, index: usize) -> bool {
        let pointer = matches!(
            self.hovered,
            Some(Target::Row(row) | Target::Action(row, _) | Target::Dead(row)) if row == index
        );
        pointer || (self.ring && !self.link_focus && self.focus == Some(index))
    }

    /// Whether the row at `index` says how its copy went.
    fn says_copied(&self, index: usize) -> bool {
        self.copy_state(index).is_some()
    }

    /// How the copy of the row at `index` went, while it says so: whether
    /// it failed.
    fn copy_state(&self, index: usize) -> Option<bool> {
        let (key, _, failed) = self.copied?;
        self.feed.rows.get(index).filter(|row| row.key == key).map(|_| failed)
    }

    /// What `position`, in window DIPs, is on.
    fn target_at(&self, position: LogicalPoint) -> Option<Target> {
        let origin = self.origin();
        let point = LogicalPoint { x: position.x - origin.x, y: position.y - origin.y };
        let size = self.panel_size();
        if point.x < 0.0 || point.x >= size.width || point.y < 0.0 || point.y >= size.height {
            return None;
        }
        if point.y < layout::HEADER {
            return layout::link(self.link_words).contains(point).then_some(Target::Link);
        }
        let slot = layout::slot_at(point.y, self.shown())?;
        let index = self.first_row + slot;
        let row = self.feed.rows.get(index)?;
        // A row that says "Copied" shows no actions, and where they were the
        // click does nothing.
        let copied = self.says_copied(index);
        for (position, action) in row.actions.iter().enumerate() {
            if layout::action(slot, position, row.actions.len()).contains(point) {
                return Some(if action.enabled && !copied { Target::Action(index, position) } else { Target::Dead(index) });
            }
        }
        Some(Target::Row(index))
    }
}

/// A rect moved by `origin`.
fn shifted(rect: LogicalRect, origin: LogicalPoint) -> LogicalRect {
    LogicalRect { left: rect.left + origin.x, top: rect.top + origin.y, right: rect.right + origin.x, bottom: rect.bottom + origin.y }
}
