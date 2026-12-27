//! Moving a run along: a step begins (a launch or an action goes out with a
//! new attempt's ticket, a wait starts, a window step first asks whether its
//! app is open, or a step that cannot run fails), a step goes through, a step
//! fails and pauses, skips or stops as it says, and a run ends where it is,
//! saying what stays open.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::window_steps::{done, launch_effects};
use super::{
    DONE_SHOWN_FOR, ENDED_SHOWN_FOR, Effect, Phase, RoutineRunner, StepWork, Ticket, WindowWork,
    chip_text,
};
use crate::config::OnFailure;
use crate::ui::StationState;
use crate::ui::copy::Phrase;

impl RoutineRunner {
    /// Whether `ticket` is the current attempt and the step is in a phase
    /// `expected` accepts.
    pub(super) fn is_current(&self, ticket: Ticket, expected: impl Fn(&Phase) -> bool) -> bool {
        self.run
            .as_ref()
            .is_some_and(|run| run.ticket == ticket && expected(&run.phase))
    }

    /// What the chip calls the step under way.
    pub(super) fn current_label(&self) -> Phrase {
        self.run
            .as_ref()
            .and_then(|run| run.plan.steps.get(run.index))
            .map_or_else(Phrase::default, |step| step.label.clone())
    }

    /// Start the step at the run's index, or end the run past the last.
    pub(super) fn begin_step(&mut self, now: Instant) -> Vec<Effect> {
        self.attempts += 1;
        let attempt = self.attempts;
        let Some(run) = self.run.as_mut() else {
            return Vec::new();
        };
        let Some(step) = run.plan.steps.get(run.index).cloned() else {
            let (line, finish) = done(run);
            // A step skipped for want of its module is said here alone.
            let shown_for = if run.not_added.is_empty() { DONE_SHOWN_FOR } else { ENDED_SHOWN_FOR };
            run.phase = Phase::Ended {
                line,
                failed: false,
                until: now + shown_for,
            };
            return finish.map(Effect::FinishOn).into_iter().collect();
        };
        run.ticket.attempt = attempt;
        run.early_exit = None;
        run.early_window = None;
        run.open_existed = false;
        run.step_started = now;
        run.stations[run.index] = StationState::Running;
        let ticket = run.ticket;
        let window = step.window.as_ref();
        let asks_first = window.is_some_and(WindowWork::asks_what_is_open);
        match &step.work {
            StepWork::Launch { .. } if asks_first => {
                run.phase = Phase::FindingOpen;
                vec![Effect::FindOpen {
                    ticket,
                    matcher: window
                        .map(|window| window.matcher.clone())
                        .unwrap_or_default(),
                }]
            }
            StepWork::Launch { .. } => {
                run.phase = Phase::Launching;
                launch_effects(&step, ticket)
            }
            StepWork::Wait(_) if window.is_some() => {
                run.phase = Phase::WaitingWindow;
                launch_effects(&step, ticket)
            }
            StepWork::Action(action) => {
                run.phase = Phase::Launching;
                vec![Effect::Action {
                    ticket,
                    action: *action,
                }]
            }
            StepWork::Hive(hive) => {
                run.phase = Phase::Launching;
                vec![Effect::Hive {
                    ticket,
                    hive: hive.clone(),
                }]
            }
            StepWork::Wait(duration) => {
                run.phase = Phase::Waiting {
                    until: now + *duration,
                };
                Vec::new()
            }
            StepWork::Unavailable(reason) => self.fail(reason.clone(), now),
            StepWork::NotAdded(reason) => {
                if !run.not_added.contains(reason) {
                    run.not_added.push(reason.clone());
                }
                self.fail(reason.clone(), now)
            }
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
    pub(super) fn fail(&mut self, reason: Phrase, now: Instant) -> Vec<Effect> {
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
    pub(super) fn end_stopped(&mut self, reason: Option<&Phrase>, failed: bool, now: Instant) {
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
