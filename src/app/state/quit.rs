//! Quitting Hexway from Settings > About, after its confirm. A change waiting
//! to be kept is reverted, a running routine stops (what it opened stays
//! open), a hive switch stops between its steps (what moved stays), the
//! settings window applies what was typed and closes, and the loop ends;
//! dropping the state then flushes the writer and releases every bar.

// -- Crate Imports --
use super::AppState;
use crate::platform::request_exit;
use crate::ui::RunChipAction;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy::QUITTING;

impl AppState {
    /// Quit Hexway.
    pub(super) fn quit_hexway(&mut self) {
        self.revert_guarded();
        if self.runs.runner.is_running() {
            self.answer_run(RunChipAction::Stop);
        }
        self.stop_switch(Phrase::new(QUITTING));
        self.close_settings();
        request_exit();
    }
}
