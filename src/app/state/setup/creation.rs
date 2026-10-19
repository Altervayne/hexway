//! "New routine" and "New quick command" from Start's edit mode. Start hides
//! and the settings window opens on the Commands and routines page: a routine
//! is made at once, with a tile at the end of the page "+ Add" was used on;
//! a quick command opens as a draft that is written, tile and all, once its
//! first field makes it whole.

// -- Crate Imports --
use super::super::AppState;
use super::super::settings_lifecycle::SettingsOpening;
use crate::config::RecordEdit;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{Creation, Page};

impl AppState {
    /// Make what Start asked for, landing on `page` when it is given.
    pub(in crate::app::state) fn create_from_start(&mut self, what: Creation, page: Option<usize>) {
        self.open_settings(SettingsOpening::Requested);
        self.with_view(|view| view.go_to(Page::Commands));
        match what {
            Creation::Routine => {
                let name = self.catalog().text(copy::NEW_ROUTINE_NAME).to_owned();
                let change = (
                    RecordEdit::NewRoutine { name },
                    Phrase::new(copy::STEP_NEW_ROUTINE),
                );
                self.commit_record(change, None, false, (page, false));
            }
            Creation::QuickCommand => self.with_view(|view| view.begin_command_draft(page)),
        }
    }
}
