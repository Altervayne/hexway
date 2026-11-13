//! A click on the History element. It records that the history was opened,
//! which clears the element's dot and keeps the time in `state.ini`, and it
//! closes any status panel the press left hidden for a switch. The panel
//! that lists the latest entries opens here; until it does, the click shows
//! no window and takes no focus.

// -- Std Imports --
use std::time::SystemTime;

// -- Crate Imports --
use super::super::AppState;

impl AppState {
    /// The History element was clicked.
    pub(in crate::app::state) fn open_history_panel(&mut self) {
        self.close_status_flyout(true);
        self.note_history_opened(SystemTime::now());
    }
}
