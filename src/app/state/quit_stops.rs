//! Every worker and watch of the app stopped within one budget as the state
//! drops, before any of its fields (`quit_bound`): every one is told first,
//! then the modules' history writes a removal it still holds and stops, then
//! the writers of what the person made are waited for until the writers'
//! deadline, then the rest until the stop deadline. On a quit Setup asked
//! for, both deadlines run from its ask. Every window of the app leaves the
//! screen first, so none shows frozen while no message loop runs; the
//! Windows taskbar came back in the quit's steps, and a tray role still held
//! (a quit that never ran them) is given back within the stop deadline. A
//! field's own drop then finds its worker stopped or let go, and waits for
//! nothing.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use crate::app::quit_bound::StopBudget;
use crate::platform::hide_own_windows;

impl Drop for AppState {
    fn drop(&mut self) {
        hide_own_windows();
        let mut budget = StopBudget::starting(Instant::now(), self.screen_tool.setup_asked());
        self.screen_tool.signal_stops();
        self.settings_app.signal_side_writers();
        self.workers.signal_stops();
        self.hives.print_screen.signal_watch_stop();
        if let Some((hook, _)) = &self.win_key {
            hook.signal_stop();
        }
        // While the workers stop: at most the tray's own stop wait.
        self.tray.role.give_back();
        let writer_by = budget.writer_deadline(Instant::now());
        self.module_history.stop_by(writer_by, budget.deadline());
        self.screen_tool.finish_stops(&mut budget);
        self.settings_app.finish_side_writers(&mut budget);
        self.workers.finish_by(&mut budget);
        let deadline = budget.deadline();
        self.hives.print_screen.finish_watch_by(deadline);
        if let Some((hook, _)) = &mut self.win_key {
            hook.finish_by(deadline);
        }
    }
}
