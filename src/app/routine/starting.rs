//! A run about to start: the application holds it while something it needs
//! arrives (the installed apps, so its steps know their windows), and the chip
//! says so meanwhile. It counts as under way, so a second routine started
//! then carries on as any routine started during a run does: refused, the
//! chip pulsing. The same routine starting for real takes its place.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{Phase, RoutineRunner, Run, RunPlan, Ticket};
use crate::ui::copy::Phrase;

impl RoutineRunner {
    /// Show `name` (the routine `routine`) as starting until `until`.
    /// Returns false when a run is already under way: it carries on, and its
    /// chip pulses.
    pub(in crate::app) fn starting(
        &mut self,
        routine: &str,
        name: Phrase,
        until: Instant,
        now: Instant,
    ) -> bool {
        let plan = RunPlan {
            routine: routine.to_owned(),
            name,
            steps: Vec::new(),
            finish_on: None,
        };
        if self.start(plan.clone(), now).is_none() {
            return false;
        }
        if let Some(run) = self.run.as_mut() {
            *run = Run {
                phase: Phase::Starting { until },
                ticket: Ticket {
                    run: run.ticket.run,
                    attempt: 0,
                },
                ..run.clone()
            };
        }
        true
    }

    /// Let go of `routine` about to start, with nothing said: it gives way
    /// to an ask. Any other run carries on.
    pub(in crate::app) fn let_go_starting(&mut self, routine: &str) {
        if self.is_starting(routine) {
            self.run = None;
        }
    }

    /// Whether the run shown is `routine` about to start.
    pub(in crate::app) fn is_starting(&self, routine: &str) -> bool {
        self.run.as_ref().is_some_and(|run| {
            matches!(run.phase, Phase::Starting { .. }) && run.plan.routine == routine
        })
    }
}
