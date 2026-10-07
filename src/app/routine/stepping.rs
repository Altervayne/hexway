//! Moving a run along: a step begins (a launch or an action goes out with a
//! new attempt's ticket, a wait starts, or a step that cannot run fails), a
//! step goes through, a step fails and pauses, skips or stops as it says, and
//! a run ends where it is, saying what stays open.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{
    DONE_SHOWN_FOR, ENDED_SHOWN_FOR, Effect, Phase, RoutineRunner, StepWork, Ticket, chip_text,
};
use crate::config::OnFailure;
use crate::ui::StationState;

impl RoutineRunner {

    /// Whether `ticket` is the current attempt and the step is in a phase
    /// `expected` accepts.
    pub(super) fn is_current(&self, ticket: Ticket, expected: impl Fn(&Phase) -> bool) -> bool {
        self.run
            .as_ref()
            .is_some_and(|run| run.ticket == ticket && expected(&run.phase))
    }

    pub(super) fn current_label(&self) -> String {
        self.run
            .as_ref()
            .and_then(|run| run.plan.steps.get(run.index))
            .map_or_else(String::new, |step| step.label.clone())
    }

    /// Start the step at the run's index, or end the run past the last.
    pub(super) fn begin_step(&mut self, now: Instant) -> Vec<Effect> {
        self.attempts += 1;
        let attempt = self.attempts;
        let Some(run) = self.run.as_mut() else {
            return Vec::new();
        };
        let Some(step) = run.plan.steps.get(run.index).cloned() else {
            let placed_any = run.plan.steps.iter().any(|step| step.places_window);
            let line = if placed_any {
                "Done; windows were not placed (this version opens them only)".to_owned()
            } else {
                "Done".to_owned()
            };
            run.phase = Phase::Ended {
                line,
                failed: false,
                until: now + DONE_SHOWN_FOR,
            };
            return Vec::new();
        };
        run.ticket.attempt = attempt;
        run.early_exit = None;
        run.step_started = now;
        run.stations[run.index] = StationState::Running;
        let ticket = run.ticket;
        match step.work {
            StepWork::Launch {
                request,
                watch_exit,
            } => {
                run.phase = Phase::Launching;
                vec![Effect::Launch {
                    ticket,
                    label: step.label,
                    request,
                    watch_exit,
                    timeout: step.timeout,
                }]
            }
            StepWork::Action(action) => {
                run.phase = Phase::Launching;
                vec![Effect::Action { ticket, action }]
            }
            StepWork::Wait(duration) => {
                run.phase = Phase::Waiting {
                    until: now + duration,
                };
                Vec::new()
            }
            StepWork::Unavailable(reason) => self.fail(reason, now),
        }
    }

    /// The step went through: on to the next.
    pub(super) fn advance(&mut self, opened: bool, now: Instant) -> Vec<Effect> {
        if let Some(run) = self.run.as_mut() {
            run.stations[run.index] = StationState::Done;
            run.opened += usize::from(opened);
            run.index += 1;
        }
        self.begin_step(now)
    }

    /// The step failed: pause and ask, skip it, or stop, as it says.
    pub(super) fn fail(&mut self, reason: String, now: Instant) -> Vec<Effect> {
        let Some(run) = self.run.as_mut() else {
            return Vec::new();
        };
        run.stations[run.index] = StationState::Failed;
        let on_failure = run
            .plan
            .steps
            .get(run.index)
            .map_or(OnFailure::Ask, |step| step.on_failure);
        match on_failure {
            OnFailure::Ask => {
                run.phase = Phase::Paused { reason, since: now };
                Vec::new()
            }
            OnFailure::Skip => {
                run.index += 1;
                self.begin_step(now)
            }
            OnFailure::Stop => {
                self.end_stopped(Some(&reason), true, now);
                Vec::new()
            }
        }
    }

    /// End the run where it is. Steps not yet started never run; what opened
    /// stays open.
    pub(super) fn end_stopped(&mut self, reason: Option<&str>, failed: bool, now: Instant) {
        let Some(run) = self.run.as_mut() else {
            return;
        };
        run.phase = Phase::Ended {
            line: chip_text::stopped_line(run, reason),
            failed,
            until: now + ENDED_SHOWN_FOR,
        };
        if failed {
            self.last_failed = Some(run.plan.routine.clone());
        }
    }
}
