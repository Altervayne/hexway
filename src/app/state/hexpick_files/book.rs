//! The colour history window's data apart from Hexpick's settings: the pick
//! history, which the app keeps in step with every pick and every clear so
//! the window never waits on the writer's debounce, and the favourites, which
//! are records of Hexpick's `settings.ini` and are starred or unstarred as
//! one step of that file, made real by the first star.

// -- Crate Imports --
use crate::app::state::AppState;
use crate::config::{HexColour, HistoryChange, favourite_operations};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

impl AppState {
    /// A colour was picked: it goes first in the list the window shows.
    pub(in crate::app::state) fn keep_pick_in_book(&mut self, colour: HexColour, size: u32) {
        let side = &mut self.settings_app.hexpick;
        side.read_colours();
        side.colours.pick(colour, size);
        self.refresh_settings_window();
    }

    /// The pick history was cleared: the list is empty, the favourites stay.
    pub(in crate::app::state) fn clear_book(&mut self) {
        let side = &mut self.settings_app.hexpick;
        side.read_colours();
        let size = side.settings().picker.history_size;
        side.colours = std::mem::take(&mut side.colours).changed(&HistoryChange::Cleared, size);
        self.refresh_settings_window();
    }

    /// Star `colour`, or take its star away, as one step of Hexpick's file.
    pub(in crate::app::state) fn toggle_favourite(&mut self, colour: HexColour) {
        let side = &self.settings_app.hexpick;
        let adding = !side.favourites().contains(&colour);
        let operations = favourite_operations(side.palettes(), colour);
        let words = if adding { copy::STEP_FAVOURITE_ADDED } else { copy::STEP_FAVOURITE_REMOVED };
        let label = Phrase::new(words).with("colour", colour.canonical_text());
        self.commit_hexpick_change(label, operations, None);
    }
}
