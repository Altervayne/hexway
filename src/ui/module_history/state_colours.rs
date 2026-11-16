//! The Colours view in the history window's state: laying its lists out,
//! the frame with its docked column, and which colour the column shows. The
//! colour shown is the one under the cursor, else the newest picked; with
//! two entries selected the one the cursor is not on is the colour it is
//! set against (marked B), and Swap moves the cursor to it. A new newest
//! pick lets go of what was chosen, so it is the one shown, as it is in the
//! colour history window.

// -- Crate Imports --
use super::colours::{colour_sections, place_colour_lines};
use super::layout::{Frame, place_lines};
use super::model::WindowItem;
use super::state::HistoryWindowState;
use crate::config::{CopyFormat, HexColour};
use crate::render::LogicalSize;
use crate::ui::Well;

/// The colour a row's swatch holds.
pub(in crate::ui) fn colour_of(item: &WindowItem) -> Option<HexColour> {
    match item.row.well {
        Well::Colour(red, green, blue) => Some(HexColour { red, green, blue }),
        _ => None,
    }
}

impl HistoryWindowState {
    /// Whether the filter shown is the Colours view.
    pub(in crate::ui) fn colours_view(&self) -> bool {
        self.filter.is_colours_view()
    }

    /// The format a colour is copied in.
    pub(in crate::ui) fn format(&self) -> CopyFormat {
        self.format
    }

    /// The window's regions, with the Colours view's column docked.
    pub(in crate::ui) fn frame(&self, size: LogicalSize, title: f32) -> Frame {
        Frame::of(size, title, self.cut().is_some()).docked(self.colours_view())
    }

    /// Lay the list out again from the model and the choices.
    pub(super) fn lay_out(&mut self) {
        self.shown = self.model.shown(self.filter, self.search.text(), self.sort);
        if self.colours_view() {
            self.sections = colour_sections(&self.model, &mut self.shown, self.sort);
            (self.placed, self.content) = place_colour_lines(&self.sections);
        } else {
            self.sections = self.model.sections(&self.shown, self.sort);
            (self.placed, self.content) = place_lines(&self.sections, self.columns());
        }
        self.follow_newest();
    }

    /// A new newest colour in the history is the one shown: what was chosen
    /// is let go.
    fn follow_newest(&mut self) {
        let newest = self.model.items().find(|item| item.kind.in_colour_history()).and_then(colour_of);
        if std::mem::replace(&mut self.newest, newest) != newest && self.colours_view() {
            self.cursor = None;
            self.picks.selection.clear();
        }
    }

    /// The entry the column shows: the colour under the cursor, else the
    /// newest picked.
    fn shown_item(&self) -> Option<&WindowItem> {
        self.cursor_row().filter(|item| item.kind.is_colour()).or_else(|| self.model.items().find(|item| item.kind.in_colour_history()))
    }

    /// The key of the entry the column shows.
    pub(in crate::ui) fn shown_key(&self) -> Option<u64> {
        self.shown_item().map(|item| item.row.key)
    }

    /// The colour the column shows.
    pub(in crate::ui) fn shown_colour(&self) -> Option<HexColour> {
        self.shown_item().and_then(colour_of)
    }

    /// The key of the entry the colour set against is on: the other of two
    /// selected, while the colour shown is one of them.
    pub(in crate::ui) fn against_key(&self) -> Option<u64> {
        let shown = self.shown_key();
        let selected = self.selected_keys();
        if selected.len() != 2 || !selected.iter().any(|key| Some(*key) == shown) {
            return None;
        }
        selected.into_iter().find(|key| Some(*key) != shown)
    }

    /// The colour the shown one is set against, when two are selected.
    pub(in crate::ui) fn against_colour(&self) -> Option<HexColour> {
        self.row(self.against_key()?).and_then(colour_of)
    }

    /// Swap: the colour set against becomes the one shown. Whether there
    /// was one.
    pub(in crate::ui) fn swap_colours(&mut self) -> bool {
        let Some(key) = self.against_key() else {
            return false;
        };
        self.cursor = Some(key);
        true
    }
}
