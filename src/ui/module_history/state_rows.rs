//! The rows of the history window in view: how far the list is scrolled and
//! which lines show, the row the keys act on (the cursor) and how it moves,
//! the pictures the application gave the rows on screen, the row that says
//! how its copy went, and the keys of the rows the last frame drew.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::layout::{Line, Placed, scroll_to_show, visible};
use super::model::WindowItem;
use super::state::HistoryWindowState;
use crate::ui::RowThumb;
use crate::ui::status::RowBoxes;

/// How long a row says how its copy went.
const COPIED_FOR: Duration = Duration::from_millis(1200);

impl HistoryWindowState {
    pub(in crate::ui) fn content_height(&self) -> f32 {
        self.content
    }

    /// The farthest the list scrolls in a viewport `viewport` high.
    pub(super) fn farthest(&self, viewport: f32) -> f32 {
        (self.content - viewport).max(0.0)
    }

    /// How far the list is scrolled in a viewport `viewport` high.
    pub(in crate::ui) fn scrolled(&self, viewport: f32) -> f32 {
        self.viewport.set(viewport);
        self.scroll.clamp(0.0, self.farthest(viewport))
    }

    /// Scroll by `delta`, down when positive. Whether it moved.
    pub(in crate::ui) fn scroll_by(&mut self, delta: f32, viewport: f32) -> bool {
        let before = self.scrolled(viewport);
        self.scroll = (before + delta).clamp(0.0, self.farthest(viewport)).round();
        self.scroll != before
    }

    /// The lines in view in a viewport `viewport` high.
    pub(in crate::ui) fn lines(&self, viewport: f32) -> &[Placed] {
        visible(&self.placed, self.scrolled(viewport), viewport)
    }

    /// The keys of the rows the last frame drew.
    pub(in crate::ui) fn on_screen(&self) -> &[u64] {
        &self.on_screen
    }

    pub(in crate::ui) fn set_on_screen(&mut self, keys: Vec<u64>) {
        self.on_screen = keys;
    }

    // ==========================
    //  The row the keys act on.
    // ==========================

    pub(in crate::ui) fn cursor(&self) -> Option<u64> {
        self.cursor
    }

    pub(in crate::ui) fn set_cursor(&mut self, key: Option<u64>) {
        self.cursor = key;
    }

    /// The place among the shown rows of the row under `key`.
    pub(super) fn cursor_index_of(&self, key: u64) -> Option<usize> {
        self.shown.iter().position(|place| self.model.item(*place).is_some_and(|item| item.row.key == key))
    }

    /// The row under `key`, when it shows.
    pub(in crate::ui) fn row(&self, key: u64) -> Option<&WindowItem> {
        let index = self.cursor_index_of(key)?;
        self.model.item(self.shown[index])
    }

    /// The row the keys act on.
    pub(in crate::ui) fn cursor_row(&self) -> Option<&WindowItem> {
        self.row(self.cursor?)
    }

    /// Whether the cursor is on the first row shown.
    pub(in crate::ui) fn cursor_on_first(&self) -> bool {
        self.cursor.and_then(|key| self.cursor_index_of(key)) == Some(0)
    }

    /// Move the cursor by `step` rows, from the first (down) or the last
    /// (up) when it has none, and scroll it into view in a viewport
    /// `viewport` high. Whether it moved.
    pub(in crate::ui) fn step_cursor(&mut self, step: isize, viewport: f32) -> bool {
        let Some(last) = self.shown.len().checked_sub(1) else {
            return false;
        };
        let current = self.cursor.and_then(|key| self.cursor_index_of(key));
        let target = match (current, step < 0) {
            (None, false) => 0,
            (None, true) => last,
            (Some(at), _) => at.saturating_add_signed(step).min(last),
        };
        self.cursor_to(target, viewport)
    }

    /// Move the cursor to the first row shown, or the last.
    pub(in crate::ui) fn cursor_end(&mut self, last: bool, viewport: f32) -> bool {
        let target = if last { self.shown.len().saturating_sub(1) } else { 0 };
        self.cursor_to(target, viewport)
    }

    pub(super) fn cursor_to(&mut self, index: usize, viewport: f32) -> bool {
        let Some(key) = self.shown.get(index).and_then(|place| self.model.item(*place)).map(|item| item.row.key) else {
            return false;
        };
        let moved = self.cursor != Some(key);
        self.cursor = Some(key);
        let before = self.scrolled(viewport);
        let scroll = match (index, self.line_of(self.shown[index])) {
            (0, _) => 0.0,
            (_, Some(line)) => scroll_to_show((line.top, line.height), before, viewport),
            (_, None) => before,
        };
        self.scroll = scroll;
        moved || self.scroll != before
    }

    /// The line of the list that holds the entry at `place`: its row, or the
    /// line of cells its cell is in.
    pub(super) fn line_of(&self, place: usize) -> Option<&Placed> {
        self.placed.iter().find(|placed| match placed.line {
            Line::Row(held) => held == place,
            Line::Cells { section, first, count } => {
                self.sections.get(section).and_then(|section| section.items.get(first..first + count)).is_some_and(|cells| cells.contains(&place))
            }
            Line::Header(_) => false,
        })
    }

    /// How many rows fill a viewport `viewport` high, at least one.
    pub(in crate::ui) fn page_rows(viewport: f32) -> isize {
        ((viewport / RowBoxes::HEIGHT).floor() as isize).max(1)
    }

    // ======================
    //  Pictures and copies.
    // ======================

    /// Take the pictures the rows on screen draw. Whether they changed.
    pub(in crate::ui) fn set_thumbs(&mut self, thumbs: Vec<(u64, RowThumb)>) -> bool {
        if thumbs == self.thumbs {
            return false;
        }
        self.thumbs = thumbs;
        true
    }

    /// How the row under `key` draws its picture: as the application gave
    /// it, else as the row says.
    pub(in crate::ui) fn thumb_of(&self, key: u64, own: RowThumb) -> RowThumb {
        self.thumbs.iter().find(|(thumb, _)| *thumb == key).map_or(own, |(_, shown)| *shown)
    }

    /// The row under `key` says how its copy went.
    pub(in crate::ui) fn mark_copied(&mut self, key: u64, now: Instant, failed: bool) {
        self.copied = Some((key, now, failed));
    }

    /// How the copy of the row under `key` went, while it says so: whether
    /// it failed.
    pub(in crate::ui) fn copied_for(&self, key: u64, now: Instant) -> Option<bool> {
        self.copied
            .filter(|(copied, at, _)| *copied == key && now.saturating_duration_since(*at) < COPIED_FOR)
            .map(|(.., failed)| failed)
    }

    /// Let go of a copy that has said its word: `None` when there was none,
    /// else whether it still shows.
    pub(in crate::ui) fn settle_copied(&mut self, now: Instant) -> Option<bool> {
        let (_, at, _) = self.copied?;
        let shows = now.saturating_duration_since(at) < COPIED_FOR;
        if !shows {
            self.copied = None;
        }
        Some(shows)
    }
}
