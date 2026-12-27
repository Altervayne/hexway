//! Every worker and watch of the app stopped within one budget as the state
//! drops, before any of its fields (`quit_bound`): every one is told first,
//! then the modules' history writes a removal it still holds and stops, then
//! the writers of what the person made, the editors' saves and the clipboard
//! history's store among them, are
//! waited for until the writers' deadline, then the rest until the stop
//! deadline. The editors' writer drops what it holds when the end was
//! forced: a quit Setup asked for, or a close from outside that found an
//! editor still open, whose edits drop unasked. On a quit Setup asked for,
//! both deadlines run from its ask. A peeked window comes back and every
//! window of the app leaves the screen first, so none shows frozen while no message loop runs; the
//! Windows taskbar came back in the quit's steps, and a tray role still held
//! (a quit that never ran them) is given back within the stop deadline. A
//! field's own drop then finds its worker stopped or let go, and waits for
//! nothing. With Explorer frozen, the fields and COM would wait on it as they
//! go, so Hexway ends there instead, its writers done and the taskbar left
//! to the guardian by the record.

// -- Std Imports --
use std::thread;
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use crate::app::quit_bound::StopBudget;
use crate::app::takeover::RestoreGuard;
use crate::platform::{end_process_now, explorer_answers_quit, hide_own_windows};

/// The exit code of a Rust program a panic ended.
const PANICKED: u8 = 101;

impl AppState {
    /// Whether Hexway quits with Explorer frozen. A module's own program
    /// docks nothing and never asks.
    fn quits_without_explorer(&self) -> bool {
        !self.role.is_module() && !explorer_answers_quit()
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        // Hiding a bar already reports to Explorer.
        self.quits_without_explorer();
        // A window peeked from a preview's card comes back before anything.
        self.flyout.preview.peek.end();
        hide_own_windows();
        let setup_asked = self.screen_tool.setup_asked();
        let mut budget = StopBudget::starting(Instant::now(), setup_asked);
        self.screen_tool.signal_stops();
        // An editor still open here met a close from outside, past the quit's
        // walk: its edits drop unasked, as on Setup's end.
        self.snap_editors.signal_stop(setup_asked.is_some() || !self.snap_editors.open.is_empty());
        if let Some(reader) = &self.entry_edits.reader {
            reader.signal_stop();
        }
        self.settings_app.signal_side_writers();
        self.workers.signal_stops();
        self.hexboard.signal_stop();
        self.ring.let_keys_go();
        self.ring.let_side_button_go();
        self.glass.signal_stop();
        self.hives.print_screen.signal_watch_stop();
        if let Some((hook, _)) = &self.win_key {
            hook.signal_stop();
        }
        // While the workers stop: at most the tray's own stop wait.
        self.tray.role.give_back();
        let writer_by = budget.writer_deadline(Instant::now());
        self.module_history.stop_by(writer_by, budget.deadline());
        self.screen_tool.finish_stops(&mut budget);
        self.snap_editors.finish_stop(&mut budget);
        self.settings_app.finish_side_writers(&mut budget);
        self.pause_unsaved_off();
        self.hexboard.finish_store(&mut budget);
        self.workers.finish_by(&mut budget);
        let deadline = budget.deadline();
        self.link_last_copies(deadline);
        self.hexboard.finish_by(deadline);
        if let Some(reader) = &mut self.entry_edits.reader {
            reader.finish_by(deadline);
        }
        self.hives.print_screen.finish_watch_by(deadline);
        self.glass.finish_by(deadline);
        if let Some((hook, _)) = &mut self.win_key {
            hook.finish_by(deadline);
        }
        if self.quits_without_explorer() {
            // A hold no step gave back is given back here, its end noted.
            drop(RestoreGuard);
            end_process_now(if thread::panicking() { PANICKED } else { 0 });
        }
    }
}
