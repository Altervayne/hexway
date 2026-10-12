//! A switch under way: each step the arranger answers counts down, lights a
//! member's segment as it lands, or names a window that was skipped; the
//! last answer ends it with a line saying what was skipped, or how many
//! windows went down. A window the person brings forward ends the switch
//! there and ends the active hive, unless it is one of the hive's; a display
//! change stops it too. Lines go on the run chip, with Undo where it can put
//! the windows back.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::AppState;
use super::hive_state::{LineUndo, expanded_path};
use super::hive_words::{
    A_WINDOW, MINIMIZED, SKIPPED_ADMINISTRATOR, SKIPPED_NOT_RESPONDING, STOP_CHOSE, ended_line,
    stopped_line,
};
use crate::app::hives::hive_steps::{HiveStep, HiveStepOutcome};
use crate::config::HiveRecord;
use crate::platform::ForeignWindow;
use crate::ui::LineOffer;
use crate::ui::copy::Phrase;

/// How long a hive's line stays on the chip.
const LINE_SHOWN_FOR: Duration = Duration::from_secs(5);

impl AppState {
    /// The arranger did one step of a switch or a put back.
    pub(super) fn on_hive_step(
        &mut self,
        window: ForeignWindow,
        number: u64,
        step: &HiveStep,
        outcome: HiveStepOutcome,
    ) {
        let title = self.window_title(window);
        let Some(switch) = self
            .hives
            .switch
            .as_mut()
            .filter(|switch| switch.number == number)
        else {
            return;
        };
        switch.waiting = switch.waiting.saturating_sub(1);
        let places_a_hive = switch.hive.is_some();
        let note = if outcome.refused() {
            Some(Phrase::new(SKIPPED_ADMINISTRATOR).with_phrase("window", title))
        } else if outcome.hung() {
            Some(Phrase::new(SKIPPED_NOT_RESPONDING).with_phrase("window", title))
        } else {
            None
        };
        match (note, outcome) {
            (Some(note), _) => {
                if !switch.notes.contains(&note) {
                    switch.notes.push(note);
                }
            }
            (None, HiveStepOutcome::Cancelled) => {}
            (None, _) if outcome.gone() => {}
            (None, _) if matches!(step, HiveStep::Minimize) => switch.minimized += 1,
            (None, _) => {
                if !switch.landed.contains(&window) {
                    switch.landed.push(window);
                }
            }
        }
        if outcome.refused() && !self.windows.refused.contains(&window) {
            self.windows.refused.push(window);
        }
        if places_a_hive {
            self.note_hive_placement(window, number, (step, outcome));
        }
        self.finish_switch_if_done();
        self.refresh_window_lists();
    }

    /// A switch whose steps all came back ends: its line says what was
    /// skipped, or, in "Only this hive", how many windows went down.
    pub(super) fn finish_switch_if_done(&mut self) {
        let done = self
            .hives
            .switch
            .as_ref()
            .is_some_and(|switch| switch.waiting == 0);
        if !done {
            return;
        }
        let Some(switch) = self.hives.switch.take() else {
            return;
        };
        self.fade_outlines();
        let mut parts = switch.notes.clone();
        if switch.minimized > 0 {
            parts.insert(0, Phrase::counted(MINIMIZED, switch.minimized));
        }
        if parts.is_empty() {
            if switch.withdraws_line_undo() {
                self.withdraw_line_undo();
            }
            return;
        }
        let undo = switch
            .hive
            .is_some()
            .then_some(LineUndo::PutBack(switch.number));
        self.note_hive_line(ended_line(switch.name, parts), undo);
    }

    /// Another window came forward: a switch under way stops there, saying
    /// whose window it was, and the active hive ends unless it is a member.
    pub(super) fn note_foreground_for_hives(&mut self, came_forward: &[isize]) {
        let Some(&bits) = came_forward.last() else {
            return;
        };
        self.maximize_if_put_back(bits);
        let stopped = self
            .hives
            .switch
            .as_ref()
            .is_some_and(|switch| !switch.windows.iter().any(|window| window.bits() == bits));
        if stopped {
            let title = self
                .windows
                .model
                .entry(bits)
                .map(|entry| entry.reading.title.clone())
                .unwrap_or_default();
            self.stop_switch(Phrase::new(STOP_CHOSE).with("window", title));
        }
        let member = self.hives.active.clone().is_some_and(|id| {
            self.hive_named(&id)
                .is_some_and(|hive| self.hive_holds(&hive, bits))
        });
        if !member {
            self.hives.active = None;
        }
    }

    /// Stop the switch under way between its next two steps, saying `why`.
    pub(super) fn stop_switch(&mut self, why: Phrase) {
        let Some(switch) = self.hives.switch.take() else {
            return;
        };
        self.fade_outlines();
        self.next_switch();
        let line = stopped_line(switch.name, why);
        let undo = switch
            .hive
            .is_some()
            .then_some(LineUndo::PutBack(switch.number));
        self.note_hive_line(line, undo);
        self.refresh_window_lists();
    }

    /// Show a hive's line on the chip, offering `undo`.
    pub(super) fn note_hive_line(&mut self, line: Phrase, undo: Option<LineUndo>) {
        self.hives.line_undo = undo;
        self.runs
            .runner
            .note_line(line, undo.is_some().then_some(LineOffer::Undo), LINE_SHOWN_FOR, Instant::now());
        self.after_runner_input(Vec::new());
    }

    /// A switch ended saying nothing: no Undo stays offered for an earlier
    /// line, which would undo something other than what was last done.
    fn withdraw_line_undo(&mut self) {
        self.hives.line_undo = None;
        if self.runs.runner.withdraw_undo() {
            self.after_runner_input(Vec::new());
        }
    }

    /// Whether the window `bits` is bound to a member of `hive`.
    fn hive_holds(&self, hive: &HiveRecord, bits: isize) -> bool {
        let candidates = self.hive_candidates();
        self.hives
            .bindings
            .tentative(hive, &candidates, &expanded_path)
            .iter()
            .any(|(_, at)| at.is_some_and(|at| candidates[at].window.bits() == bits))
    }

    /// A window's title as the model last read it.
    pub(super) fn window_title(&self, window: ForeignWindow) -> Phrase {
        self.windows
            .model
            .entry_of(window)
            .map(|entry| entry.reading.title.clone())
            .filter(|title| !title.is_empty())
            .map_or_else(|| Phrase::new(A_WINDOW), Phrase::verbatim)
    }
}
