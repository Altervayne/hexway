//! What the chip and a routine's tile say about the run: the step under way
//! (how long it has waited for its app or its window, from 3 s on, and the
//! placing of its window), the pause notice with its count down, and the line
//! a stopped run ends on, which always says that what opened stays open.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{PAUSE_LIMIT, Phase, RoutineRunner, Run, StepWork, WAIT_SHOWN_AFTER};
use crate::ui::{RoutineProgress, RunChipMode, RunChipView};

/// The line a stopped run ends on.
pub(super) fn stopped_line(run: &Run, reason: Option<&str>) -> String {
    let count = run.plan.steps.len();
    let at = (run.index + 1).min(count.max(1));
    let left = if run.opened > 0 {
        "what opened stays open"
    } else {
        "nothing was opened"
    };
    match reason {
        Some(reason) => format!("Stopped at step {at} of {count}: {reason}; {left}."),
        None => format!("Stopped at step {at} of {count}; {left}."),
    }
}

impl RoutineRunner {
    /// What the chip shows at `now`, while there is a run to show.
    pub(in crate::app) fn chip_view(&self, now: Instant) -> Option<RunChipView> {
        let Some(run) = self.run.as_ref() else {
            return self.notice.as_ref().map(|notice| RunChipView {
                name: notice.name.clone(),
                stations: Vec::new(),
                step: 1,
                mode: RunChipMode::Ended {
                    line: notice.line.clone(),
                    failed: notice.failed,
                    undo: notice.undo,
                },
                pulsing: false,
            });
        };
        let count = run.plan.steps.len();
        let step = (run.index + 1).min(count.max(1));
        let mode = match &run.phase {
            Phase::Starting { .. } => RunChipMode::Running {
                line: "Starting...".to_owned(),
            },
            Phase::Launching
            | Phase::WaitingExit
            | Phase::Waiting { .. }
            | Phase::FindingOpen
            | Phase::WaitingWindow
            | Phase::Placing { .. } => RunChipMode::Running {
                line: running_line(run, now),
            },
            Phase::Paused { reason, since } => {
                let waited = now.saturating_duration_since(*since);
                let seconds_left = PAUSE_LIMIT.saturating_sub(waited).as_secs_f32().ceil() as u32;
                RunChipMode::Paused {
                    notice: format!(
                        "{} paused at step {step} of {count}: {reason}.",
                        run.plan.name
                    ),
                    seconds_left,
                }
            }
            Phase::Ended { line, failed, .. } => RunChipMode::Ended {
                line: line.clone(),
                failed: *failed,
                undo: false,
            },
        };
        Some(RunChipView {
            name: run.plan.name.clone(),
            stations: run.stations.clone(),
            step,
            mode,
            pulsing: run.pulse_until.is_some_and(|until| now < until),
        })
    }

    /// The run as a routine's tile shows it: the one under way, or the last
    /// one that stopped on a failure.
    pub(in crate::app) fn progress(&self) -> Option<RoutineProgress> {
        match &self.run {
            Some(run) if !matches!(run.phase, Phase::Ended { failed: false, .. }) => {
                Some(RoutineProgress {
                    routine: run.plan.routine.clone(),
                    stations: run.stations.clone(),
                    failed: matches!(run.phase, Phase::Ended { failed: true, .. }),
                })
            }
            _ => self.last_failed.as_ref().map(|routine| RoutineProgress {
                routine: routine.clone(),
                stations: Vec::new(),
                failed: true,
            }),
        }
    }
}

/// What the step under way is doing.
fn running_line(run: &Run, now: Instant) -> String {
    let Some(step) = run.plan.steps.get(run.index) else {
        return String::new();
    };
    let waited = now.saturating_duration_since(run.step_started);
    match (&run.phase, &step.work) {
        (Phase::Waiting { until }, _) => {
            let left = until.saturating_duration_since(now).as_secs_f32().ceil() as u64;
            format!("Waiting {left} s")
        }
        (Phase::Placing { .. }, _) => format!("placing {}", step.label),
        (Phase::WaitingWindow, StepWork::Wait(_)) => {
            format!("waiting for a window ({} s)", waited.as_secs())
        }
        (_, StepWork::Launch { .. }) if waited >= WAIT_SHOWN_AFTER => {
            format!("waiting for {} ({} s)", step.label, waited.as_secs())
        }
        _ => step.label.clone(),
    }
}
