//! What the chip and a routine's tile say about the run: the step under way
//! (how long it has waited for its app or its window, from 3 s on, and the
//! placing of its window), the pause notice with its count down, and the line
//! a stopped run ends on, which always says that what opened stays open. The
//! words are phrases, worded in the language active when the chip is drawn.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::{PAUSE_LIMIT, Phase, RoutineRunner, Run, StepWork, WAIT_SHOWN_AFTER};
use crate::locale::{Catalog, PluralKey, TemplateKey, TextKey};
use crate::ui::copy::{Phrase, seconds_phrase};
use crate::ui::{EditorRun, RoutineProgress, RunChipMode, RunChipView};

const STARTING: TextKey = TextKey::new("routine.starting");
pub(super) const WAITING: TemplateKey<1> = TemplateKey::new("routine.waiting", ["time"]);
const PLACING: TemplateKey<1> = TemplateKey::new("routine.placing", ["step"]);
const WAITING_WINDOW: TemplateKey<1> = TemplateKey::new("routine.waiting_window", ["time"]);
const WAITING_FOR: TemplateKey<2> = TemplateKey::new("routine.waiting_for", ["step", "time"]);
const PAUSED: TemplateKey<4> =
    TemplateKey::new("routine.paused", ["name", "at", "steps", "reason"]);
const STOPPED_OPENED: TemplateKey<3> =
    TemplateKey::new("routine.stopped.opened_reason", ["at", "steps", "reason"]);
const STOPPED_NOTHING: TemplateKey<3> =
    TemplateKey::new("routine.stopped.nothing_reason", ["at", "steps", "reason"]);
const STOPPED_OPENED_PLAIN: TemplateKey<2> =
    TemplateKey::new("routine.stopped.opened", ["at", "steps"]);
const STOPPED_NOTHING_PLAIN: TemplateKey<2> =
    TemplateKey::new("routine.stopped.nothing", ["at", "steps"]);
pub(super) const DECLINED: TextKey = TextKey::new("routine.declined");
pub(super) const EXIT_CODE: TemplateKey<2> =
    TemplateKey::new("routine.exit_code", ["step", "code"]);
pub(super) const NO_START: TemplateKey<2> = TemplateKey::new("routine.no_start", ["step", "time"]);
pub(super) const NO_WINDOW: TemplateKey<2> =
    TemplateKey::new("routine.no_window", ["step", "time"]);
pub(super) const NO_WINDOW_OPEN_ONE: TemplateKey<2> =
    TemplateKey::new("routine.no_window_open_one", ["step", "time"]);
pub(super) const PLACE_TIMEOUT: TemplateKey<1> =
    TemplateKey::new("routine.place_timeout", ["step"]);
pub(super) const MAIN_SCREEN: PluralKey<1> = PluralKey::new("routine.main_screen", ["screen"]);
pub(super) const DONE: TextKey = TextKey::new("routine.done");
pub(super) const DONE_NOTES: TemplateKey<1> = TemplateKey::new("routine.done_notes", ["notes"]);
pub(super) const NOTES: TemplateKey<2> = TemplateKey::new("common.notes", ["first", "next"]);

/// A length of time counted in whole seconds.
pub(super) fn whole_seconds(duration: Duration) -> Phrase {
    seconds_phrase(duration.as_secs().saturating_mul(1000))
}

/// The step number shown and the count of steps.
fn step_numbers(run: &Run) -> (String, String) {
    let count = run.plan.steps.len();
    let at = (run.index + 1).min(count.max(1));
    (at.to_string(), count.to_string())
}

/// The line a stopped run ends on.
pub(super) fn stopped_line(run: &Run, reason: Option<&Phrase>) -> Phrase {
    let (at, steps) = step_numbers(run);
    let opened = run.opened > 0;
    let phrase = match (reason, opened) {
        (Some(_), true) => Phrase::new(STOPPED_OPENED),
        (Some(_), false) => Phrase::new(STOPPED_NOTHING),
        (None, true) => Phrase::new(STOPPED_OPENED_PLAIN),
        (None, false) => Phrase::new(STOPPED_NOTHING_PLAIN),
    }
    .with("at", at)
    .with("steps", steps);
    match reason {
        Some(reason) => phrase.with_phrase("reason", reason.clone()),
        None => phrase,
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
                    offer: notice.offer,
                    swatch: notice.swatch,
                    note: notice.note.clone(),
                },
                pulsing: false,
            });
        };
        let count = run.plan.steps.len();
        let step = (run.index + 1).min(count.max(1));
        let mode = match &run.phase {
            Phase::Starting { .. } => RunChipMode::Running {
                line: Phrase::new(STARTING),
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
                let (at, steps) = step_numbers(run);
                RunChipMode::Paused {
                    notice: Phrase::new(PAUSED)
                        .with_phrase("name", run.plan.name.clone())
                        .with("at", at)
                        .with("steps", steps)
                        .with_phrase("reason", reason.clone()),
                    seconds_left,
                }
            }
            Phase::Ended { line, failed, .. } => RunChipMode::Ended {
                line: line.clone(),
                failed: *failed,
                offer: None,
                swatch: None,
                note: None,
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

    /// The run as its routine's editor shows it, the reason a pause waits
    /// on worded in `catalog`: each step's station, the step under way.
    pub(in crate::app) fn editor_run(&self, catalog: &Catalog) -> Option<EditorRun> {
        let run = self.run.as_ref()?;
        let paused = match &run.phase {
            Phase::Paused { reason, .. } => Some(reason.render(catalog)),
            _ => None,
        };
        Some(EditorRun {
            routine: format!("routine.{}", run.plan.routine),
            stations: run.stations.clone(),
            at: run.index,
            paused,
            running: !matches!(run.phase, Phase::Ended { .. }),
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
fn running_line(run: &Run, now: Instant) -> Phrase {
    let Some(step) = run.plan.steps.get(run.index) else {
        return Phrase::default();
    };
    let waited = now.saturating_duration_since(run.step_started);
    let waited_seconds = || whole_seconds(Duration::from_secs(waited.as_secs()));
    match (&run.phase, &step.work) {
        (Phase::Waiting { until }, _) => {
            let left = until.saturating_duration_since(now).as_secs_f32().ceil() as u64;
            Phrase::new(WAITING).with_phrase("time", whole_seconds(Duration::from_secs(left)))
        }
        (Phase::Placing { .. }, _) => Phrase::new(PLACING).with_phrase("step", step.label.clone()),
        (Phase::WaitingWindow, StepWork::Wait(_)) => {
            Phrase::new(WAITING_WINDOW).with_phrase("time", waited_seconds())
        }
        (_, StepWork::Launch { .. }) if waited >= WAIT_SHOWN_AFTER => Phrase::new(WAITING_FOR)
            .with_phrase("step", step.label.clone())
            .with_phrase("time", waited_seconds()),
        _ => step.label.clone(),
    }
}
