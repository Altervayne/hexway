//! This Hexway's busy marks for a setup: checked on the clock's tick, and as
//! a recording starts and ends, an editor's edits among them in Hexway and in
//! a module's own program alike, and put on the host only when they changed,
//! so a setup reading them sees at most a second's lag and an idle Hexway
//! writes nothing.

// -- Crate Imports --
use super::super::AppState;
use crate::app::busy_marks::BusyMarks;
use crate::app::takeover::TakeoverPhase;

impl AppState {
    /// Put on the host what a quit would end now, when it changed.
    pub(in crate::app::state) fn mark_busy_for_setup(&mut self) {
        let unsaved = self.snap_editors.holds_unsaved();
        let marks = BusyMarks {
            holds_taskbar: self.takeover.hold.is_some(),
            routine: self.runs.runner.is_running(),
            trial: matches!(self.takeover.phase, TakeoverPhase::Trial { .. }),
            keep_or_revert: self.screens.waits_for_keep(),
            bluetooth: self.status.guards_bluetooth(),
            recording: self.screen_tool.records(),
            unsaved_edit: unsaved,
            exporting: self.snap_editors.holds_export(),
            asks_first: unsaved,
        };
        self.update_ticked(&marks);
        let marks = marks.bits();
        if marks != self.takeover.marked_busy {
            self.host.handle().mark_busy_for_setup(marks);
            self.takeover.marked_busy = marks;
        }
    }
}
