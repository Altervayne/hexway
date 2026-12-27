//! When the runner acts on its own: a step that never started times out, a
//! window that never appeared fails its step, a placement that never answered
//! lets its step go on, a hidden run that outlives its step counts as
//! started, a wait ends, a pause stops itself after 30 s, an ended run's line
//! and a notice go, and the chip counts the seconds of a wait, of a slow
//! start, and of a pause.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::chip_text::{NO_START, NO_WINDOW, NO_WINDOW_OPEN_ONE, whole_seconds};
use super::{Effect, PAUSE_LIMIT, Phase, RoutineRunner, WAIT_SHOWN_AFTER};
use crate::ui::copy::Phrase;

impl RoutineRunner {
    /// The timer woke the runner at `now`: whatever is due happens, and a
    /// line that waited for a run that ends here starts its time.
    pub(in crate::app) fn tick(&mut self, now: Instant) -> Vec<Effect> {
        let effects = self.tick_run(now);
        self.tick_notice(now);
        effects
    }

    /// What is due in the run at `now`.
    fn tick_run(&mut self, now: Instant) -> Vec<Effect> {
        let Some(run) = self.run.as_mut() else {
            return Vec::new();
        };
        if run.pulse_until.is_some_and(|until| now >= until) {
            run.pulse_until = None;
        }
        let timeout = run
            .plan
            .steps
            .get(run.index)
            .map_or(Duration::ZERO, |step| step.timeout);
        let timed_out = now >= run.step_started + timeout;
        let open_existed = run.open_existed;
        match run.phase.clone() {
            Phase::Launching | Phase::FindingOpen if timed_out => {
                let reason = Phrase::new(NO_START)
                    .with_phrase("step", self.current_label())
                    .with_phrase("time", whole_seconds(timeout));
                self.fail(reason, now)
            }
            Phase::WaitingWindow if timed_out => {
                let key = if open_existed {
                    NO_WINDOW_OPEN_ONE
                } else {
                    NO_WINDOW
                };
                let reason = Phrase::new(key)
                    .with_phrase("step", self.current_label())
                    .with_phrase("time", whole_seconds(timeout));
                self.fail(reason, now)
            }
            Phase::Placing { until } if now >= until => self.placement_timed_out(now),
            Phase::Starting { until } if now >= until => {
                self.run = None;
                Vec::new()
            }
            Phase::WaitingExit if timed_out => self.advance(true, now),
            Phase::Waiting { until } if now >= until => self.advance(false, now),
            Phase::Paused { reason, since } if now >= since + PAUSE_LIMIT => {
                self.end_stopped(Some(&reason), true, now);
                Vec::new()
            }
            Phase::Ended { until, .. } if now >= until => {
                self.run = None;
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// When the runner next wants waking: a deadline, or the next second the
    /// chip counts.
    pub(in crate::app) fn next_wake(&self, now: Instant) -> Option<Instant> {
        let notice = self.notice_wake(now);
        let Some(run) = self.run.as_ref() else {
            return notice;
        };
        let next_second = |from: Instant, after: Duration| {
            let elapsed = now.saturating_duration_since(from);
            if elapsed < after {
                from + after
            } else {
                from + Duration::from_secs(elapsed.as_secs() + 1)
            }
        };
        let timeout = run
            .plan
            .steps
            .get(run.index)
            .map_or(Duration::ZERO, |step| step.timeout);
        let due = match &run.phase {
            Phase::Launching | Phase::WaitingExit | Phase::FindingOpen | Phase::WaitingWindow => {
                (run.step_started + timeout).min(next_second(run.step_started, WAIT_SHOWN_AFTER))
            }
            Phase::Placing { until } | Phase::Starting { until } => *until,
            Phase::Waiting { until } => (*until).min(next_second(run.step_started, Duration::ZERO)),
            Phase::Paused { since, .. } => {
                (*since + PAUSE_LIMIT).min(next_second(*since, Duration::ZERO))
            }
            Phase::Ended { until, .. } => *until,
        };
        let due = run.pulse_until.map_or(due, |pulse| pulse.min(due));
        Some(notice.map_or(due, |notice| notice.min(due)))
    }
}
