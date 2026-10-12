//! Hexway's indicators as the bars show them: the devices in use from the
//! snapshot the indicators worker fills, and the input language of the
//! window in front, read on the foreground's change and on Windows' notice
//! that the language changed. A bar lays itself out again only when the set
//! of indicators changes.

// -- Crate Imports --
use super::super::AppState;
use crate::app::status::{indicators_shown, language_shown};
use crate::platform::foreground_input_language;

impl AppState {
    /// The window in front changed, or its language did: read it again.
    pub(in crate::app::state) fn follow_input_language(&mut self) {
        let reading = foreground_input_language();
        if reading == self.status.language {
            return;
        }
        self.status.language = reading;
        self.refresh_bar_indicators();
    }

    /// Hand every bar the indicators that show, repainting the ones that
    /// changed; an open card says them again.
    pub(in crate::app::state) fn refresh_bar_indicators(&mut self) {
        let language = language_shown(self.status.language.as_ref());
        let shown = indicators_shown(&self.status.shown.indicators, language);
        for bar in &mut self.bars {
            if bar.bar.set_indicators(shown.clone()) {
                bar.handle.invalidate_all();
            }
        }
        self.refresh_hover_card();
    }
}
