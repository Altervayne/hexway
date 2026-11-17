//! The screen tools' workers stopped as the state drops, within the quit's
//! one budget: every one is told first, then the pick history's writer and
//! the capture saves are waited for, each with its floor once the deadline
//! passed, then the recorders and the rest by the deadline.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::ScreenTool;
use super::snap_output::SnapOutput;
use crate::app::quit_bound::StopBudget;

impl ScreenTool {
    /// Whether a still is on its way to its save and its history note: one
    /// awaiting its encoding, its clipboard or its save, or one a newer
    /// capture replaced while it was being saved. A quit waits for it within
    /// its cap, so a still saved before the cap passes has its note. A save
    /// still under way at the cap may land as the state drops: the file is
    /// kept, with no note. A still whose save was not asked yet at the cap is
    /// not saved, and nothing of it is written.
    pub(in crate::app::state) fn stills_owed(&self) -> bool {
        self.snap_pending.is_some() || self.snap_output.as_ref().is_some_and(SnapOutput::saves_awaited)
    }

    /// Tell every worker of the screen tools to stop, without waiting.
    pub(in crate::app::state) fn signal_stops(&self) {
        if let Some(history) = &self.history {
            history.signal_stop();
        }
        if let Some(snap_output) = &self.snap_output {
            snap_output.signal_stop();
        }
        self.signal_recording_stops();
        if let Some(capture) = &self.capture {
            capture.signal_stop();
        }
        self.snap_elements.signal_stop();
    }

    /// Wait for every worker told to stop, against `budget`: the writers of
    /// what the person made first, then the rest by the shared deadline.
    pub(in crate::app::state) fn finish_stops(&mut self, budget: &mut StopBudget) {
        if let Some(history) = &mut self.history {
            history.finish_by(budget.writer_deadline(Instant::now()));
        }
        if let Some(snap_output) = &mut self.snap_output {
            snap_output.finish_by(budget.writer_deadline(Instant::now()));
        }
        let deadline = budget.deadline();
        self.finish_recording_stops(deadline);
        if let Some(capture) = &mut self.capture {
            capture.finish_by(deadline);
        }
        self.snap_elements.finish_by(deadline);
    }
}
