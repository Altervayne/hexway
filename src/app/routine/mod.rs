//! The routine runner: one run at a time, its steps in order, as a state
//! machine on the UI thread, where every input arrives: a launch outcome, a
//! hidden run's exit code, the one wake-up timer, the chip's buttons. Each
//! input carries the moment it happened, so the machine runs on an injected
//! clock. Every launch goes out with a ticket naming its run and its attempt;
//! an outcome for an abandoned run, a skipped step or an earlier attempt
//! carries an old ticket and is ignored, which is what keeps Stop, Skip,
//! Retry and timeouts free of races. A step may wait for its window, found
//! by the application among the windows that appear, and have it placed;
//! a window that comes too late or for an old ticket is never placed.
//! Nothing that opened is ever closed: stopping only drops the steps not yet
//! started, and says so.

// Submodules.
mod chip_text;
mod notice;
#[cfg(test)]
mod module_lines_tests;
#[cfg(test)]
mod runner_tests;
mod starting;
mod step_app;
mod stepping;
mod timing;
mod vocabulary;
mod window_steps;
#[cfg(test)]
mod window_steps_tests;

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::ui::StationState;
use crate::ui::copy::Phrase;

use notice::Notice;
pub(super) use step_app::{own_runs, rematched, rematched_targets};
pub(super) use vocabulary::{
    Answer, Effect, FoundWindow, LaunchReport, PlaceReport, PlannedStep, RunPlan, StepWork, Ticket,
    WindowWork,
};

/// How long a paused run waits for an answer before it stops.
pub(super) const PAUSE_LIMIT: Duration = Duration::from_secs(30);
/// From when a step that has not started shows how long it has waited.
pub(super) const WAIT_SHOWN_AFTER: Duration = Duration::from_secs(3);
/// How long the chip stays after a run that went through, and after one that
/// did not.
const DONE_SHOWN_FOR: Duration = Duration::from_millis(1200);
const ENDED_SHOWN_FOR: Duration = Duration::from_secs(10);
/// How long a refused second start makes the chip pulse.
const PULSE_FOR: Duration = Duration::from_millis(2700);
/// How long a placement may take before its step goes on without it.
const PLACE_LIMIT: Duration = Duration::from_secs(5);

// #########
// # State #
// #########

/// Where the current step is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    /// About to start: what it needs has not arrived (`starting`).
    Starting {
        until: Instant,
    },
    /// Sent; its outcome has not come.
    Launching,
    /// A hidden run started; its exit has not come.
    WaitingExit,
    /// Asking whether a window of the step's app is already open.
    FindingOpen,
    /// Started; its window has not appeared.
    WaitingWindow,
    /// Its window is being put in its place.
    Placing {
        until: Instant,
    },
    Waiting {
        until: Instant,
    },
    Paused {
        reason: Phrase,
        since: Instant,
    },
    Ended {
        line: Phrase,
        failed: bool,
        until: Instant,
    },
}

/// The run under way, or the one whose last line the chip still shows.
#[derive(Clone, Debug)]
pub(super) struct Run {
    pub(super) plan: RunPlan,
    pub(super) index: usize,
    pub(super) phase: Phase,
    pub(super) stations: Vec<StationState>,
    ticket: Ticket,
    pub(super) step_started: Instant,
    /// Steps that launched something.
    pub(super) opened: usize,
    pub(super) pulse_until: Option<Instant>,
    /// A hidden run's exit that came before word that it started: applied
    /// when that word comes, if it is for the same attempt.
    early_exit: Option<(Ticket, Option<i32>)>,
    /// A step's window that appeared before word that it started.
    early_window: Option<(Ticket, FoundWindow)>,
    /// Each step's window, once found.
    pub(super) found: Vec<Option<FoundWindow>>,
    /// A window of the waiting step's app was open before it started.
    pub(super) open_existed: bool,
    /// What the end line says of modules steps needed.
    pub(super) not_added: Vec<Phrase>,
    /// What the end line says of windows that went elsewhere or stayed.
    pub(super) not_placed: Vec<Phrase>,
    /// The screens placements fell back from, one entry per window.
    pub(super) on_main_screen: Vec<Phrase>,
}

/// The runner.
#[derive(Debug, Default)]
pub(super) struct RoutineRunner {
    pub(super) run: Option<Run>,
    runs_started: u64,
    attempts: u64,
    /// The routine whose last run stopped on a failure.
    pub(super) last_failed: Option<String>,
    pub(super) notice: Option<Notice>,
    /// A line that waits for the one on the chip to go.
    next_notice: Option<Notice>,
}

impl RoutineRunner {
    /// Whether a run is under way (not one whose last line still shows).
    pub(super) fn is_running(&self) -> bool {
        self.run
            .as_ref()
            .is_some_and(|run| !matches!(run.phase, Phase::Ended { .. }))
    }

    /// The place in its plan of the step under way, while a run runs.
    pub(super) fn current_index(&self) -> Option<usize> {
        let run = self.run.as_ref().filter(|run| !matches!(run.phase, Phase::Ended { .. }))?;
        Some(run.index)
    }

    /// The attempt launches may still belong to: a launch queued for any
    /// other run, or an earlier attempt of a step, is dropped unrun.
    pub(super) fn live_ticket(&self) -> Option<Ticket> {
        match &self.run {
            Some(run) if !matches!(run.phase, Phase::Ended { .. }) => Some(run.ticket),
            _ => None,
        }
    }

    /// Start `plan`. `None` when a run is already under way: it carries on,
    /// and its chip pulses.
    pub(super) fn start(&mut self, plan: RunPlan, now: Instant) -> Option<Vec<Effect>> {
        if self.is_running() && !self.is_starting(&plan.routine) {
            if let Some(run) = self.run.as_mut() {
                run.pulse_until = Some(now + PULSE_FOR);
            }
            return None;
        }
        self.runs_started += 1;
        if self.last_failed.as_deref() == Some(plan.routine.as_str()) {
            self.last_failed = None;
        }
        let stations = vec![StationState::Pending; plan.steps.len()];
        let found = vec![None; plan.steps.len()];
        self.run = Some(Run {
            plan,
            index: 0,
            phase: Phase::Launching,
            stations,
            ticket: Ticket {
                run: self.runs_started,
                attempt: 0,
            },
            step_started: now,
            opened: 0,
            pulse_until: None,
            early_exit: None,
            early_window: None,
            found,
            open_existed: false,
            not_added: Vec::new(),
            not_placed: Vec::new(),
            on_main_screen: Vec::new(),
        });
        Some(self.begin_step(now))
    }

    /// A launch's outcome came.
    pub(super) fn on_launch(
        &mut self,
        ticket: Ticket,
        report: LaunchReport,
        now: Instant,
    ) -> Vec<Effect> {
        if !self.is_current(ticket, |phase| matches!(phase, Phase::Launching)) {
            return Vec::new();
        }
        match report {
            LaunchReport::Started => self.started(ticket, now),
            LaunchReport::Watching => {
                let early = self.run.as_mut().and_then(|run| {
                    run.phase = Phase::WaitingExit;
                    run.early_exit.take().filter(|(early, _)| *early == ticket)
                });
                match early {
                    Some((_, code)) => self.on_exit(ticket, code, now),
                    None => Vec::new(),
                }
            }
            LaunchReport::Declined => self.fail(Phrase::new(chip_text::DECLINED), now),
            LaunchReport::Failed(reason) => self.fail(reason, now),
        }
    }

    /// A hidden run ended with `code`, or was still running when the step's
    /// time ran out (`None`), which counts as started.
    pub(super) fn on_exit(
        &mut self,
        ticket: Ticket,
        code: Option<i32>,
        now: Instant,
    ) -> Vec<Effect> {
        if self.is_current(ticket, |phase| matches!(phase, Phase::Launching)) {
            if let Some(run) = self.run.as_mut() {
                run.early_exit = Some((ticket, code));
            }
            return Vec::new();
        }
        if !self.is_current(ticket, |phase| matches!(phase, Phase::WaitingExit)) {
            return Vec::new();
        }
        match code {
            Some(0) | None => self.advance(true, now),
            Some(code) => {
                let reason = Phrase::new(chip_text::EXIT_CODE)
                    .with_phrase("step", self.current_label())
                    .with("code", code.to_string());
                self.fail(reason, now)
            }
        }
    }

    /// A Hexway action ran.
    pub(super) fn on_action_done(&mut self, ticket: Ticket, now: Instant) -> Vec<Effect> {
        if !self.is_current(ticket, |phase| matches!(phase, Phase::Launching)) {
            return Vec::new();
        }
        self.advance(false, now)
    }

    /// An answer from the chip: Stop at any time; Retry and Skip while paused.
    pub(super) fn on_answer(&mut self, answer: Answer, now: Instant) -> Vec<Effect> {
        let Some(run) = self.run.as_mut() else {
            return Vec::new();
        };
        let paused = matches!(run.phase, Phase::Paused { .. });
        match answer {
            Answer::Stop if !matches!(run.phase, Phase::Ended { .. }) => {
                let reason = match &run.phase {
                    Phase::Paused { reason, .. } => Some(reason.clone()),
                    _ => None,
                };
                self.end_stopped(reason.as_ref(), paused, now);
                Vec::new()
            }
            Answer::Retry if paused => self.begin_step(now),
            Answer::Skip if paused => {
                run.index += 1;
                self.begin_step(now)
            }
            _ => Vec::new(),
        }
    }

    /// The chip's close button: the last line or the notice goes.
    pub(super) fn close(&mut self) {
        if !self.is_running() {
            // A line that waited behind the run just closed shows now.
            if self.run.take().is_none() || !self.notice.as_ref().is_some_and(Notice::waits) {
                self.drop_notice();
            }
        }
    }
}
