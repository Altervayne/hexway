//! The second look at a hive's members: 500 ms after a switch placed a
//! member in its normal state, it is looked at once. One that moved with no
//! drag seen is placed once more and then left alone, as a routine's window
//! is, never fought. A put back, a new switch or a display change moves the
//! live switch number on, and every look still waiting for the old one is
//! dropped; a person dragging the window drops its look too.

// -- Std Imports --
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::HIVE_SETTLE_TIMER;
use crate::app::arranger_jobs::ArrangeJob;
use crate::app::hives::hive_steps::{HiveStep, HiveStepOutcome};
use crate::platform::{ForeignWindow, PlaceOutcome, PlaceState, PlaceTarget, ScreenRectangle};

/// How long after a placement the member is looked at again.
const SETTLE_WAIT: Duration = Duration::from_millis(500);

/// A placed member waiting for its second look.
struct Waiting {
    window: ForeignWindow,
    generation: u32,
    target: PlaceTarget,
    frame: ScreenRectangle,
    due: Instant,
    /// The switch that placed it.
    switch: u64,
}

/// The members waiting for their second look.
#[derive(Default)]
pub(in crate::app::state) struct HiveSettle {
    waiting: Vec<Waiting>,
}

impl AppState {
    /// A switch step came back: a member placed in its normal state waits
    /// for its second look.
    pub(in crate::app::state) fn note_hive_placement(
        &mut self,
        window: ForeignWindow,
        switch: u64,
        (step, outcome): (&HiveStep, HiveStepOutcome),
    ) {
        let (HiveStep::Place(target), HiveStepOutcome::Placed(PlaceOutcome::Placed(frame) | PlaceOutcome::Clamped(frame))) =
            (step, outcome)
        else {
            return;
        };
        let Some(generation) = self.windows.model.entry_of(window).map(|entry| entry.generation) else {
            return;
        };
        if target.state != PlaceState::Normal {
            return;
        }
        let waiting = &mut self.hives.settle.waiting;
        waiting.retain(|kept| kept.window != window);
        waiting.push(Waiting {
            window,
            generation,
            target: target.clone(),
            frame,
            due: Instant::now() + SETTLE_WAIT,
            switch,
        });
        let _ = self.host.handle().start_interval_timer(HIVE_SETTLE_TIMER, SETTLE_WAIT);
    }

    /// A person started dragging or sizing `bits`: its place is theirs.
    pub(in crate::app::state) fn forget_hive_settle(&mut self, bits: isize) {
        self.hives.settle.waiting.retain(|kept| kept.window.bits() != bits);
    }

    /// The looks that are due: a member that moved while its switch is
    /// still the live one is placed once more.
    pub(in crate::app::state) fn on_hive_settle_timer(&mut self) {
        self.host.handle().stop_timer(HIVE_SETTLE_TIMER);
        let now = Instant::now();
        let live = self.hives.live.load(Ordering::SeqCst);
        let waiting = std::mem::take(&mut self.hives.settle.waiting);
        let (due, waiting) = split_due(waiting, (live, now), |kept| (kept.switch, kept.due));
        self.hives.settle.waiting = waiting;
        for member in due {
            let same = self
                .windows
                .model
                .entry_of(member.window)
                .is_some_and(|entry| entry.generation == member.generation);
            let moved = member
                .window
                .visible_frame()
                .is_some_and(|frame| frame != member.frame);
            if same && moved {
                let job = ArrangeJob::Place {
                    ticket: None,
                    generation: member.generation,
                    target: member.target.clone(),
                };
                self.send_arrangement(member.window, job);
            }
        }
        if let Some(next) = self.hives.settle.waiting.iter().map(|kept| kept.due).min() {
            let wait = next.saturating_duration_since(now);
            let _ = self.host.handle().start_interval_timer(HIVE_SETTLE_TIMER, wait);
        }
    }
}

/// Of `looks`, those due at `now` and those still waiting, each placed by
/// the switch `live`; a look `of` names another switch is dropped.
fn split_due<Look>(
    looks: Vec<Look>,
    (live, now): (u64, Instant),
    of: impl Fn(&Look) -> (u64, Instant),
) -> (Vec<Look>, Vec<Look>) {
    looks
        .into_iter()
        .filter(|look| of(look).0 == live)
        .partition(|look| of(look).1 <= now)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::split_due;
    use std::time::{Duration, Instant};

    #[test]
    fn only_the_live_switchs_looks_stay_and_the_due_ones_are_taken() {
        let now = Instant::now();
        let later = now + Duration::from_millis(300);
        let looks = vec![("due", 7, now), ("later", 7, later), ("old switch", 6, now)];
        let (due, waiting) = split_due(looks, (7, now), |look| (look.1, look.2));
        assert_eq!(due.iter().map(|look| look.0).collect::<Vec<_>>(), ["due"]);
        assert_eq!(waiting.iter().map(|look| look.0).collect::<Vec<_>>(), ["later"]);
    }
}
