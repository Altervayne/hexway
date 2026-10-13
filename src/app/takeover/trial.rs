//! The takeover's phases on a clock the caller hands in: beside the Windows
//! taskbar, on trial for 15 seconds after it hides, or kept. Until Keep,
//! nothing records that the taskbar should stay hidden, so a crash during
//! the trial ends on Windows' taskbar. A trial with no answer gives the
//! taskbar back. And when to stop hiding it again: Explorer shows its hidden
//! taskbar on every layout pass, which is hidden again as one; only Explorer
//! answering every hide at once for 10 s stops the hiding, since a taskbar
//! that flickers is worse than two taskbars.

// -- Std Imports --
use std::time::Duration;

/// How long a takeover waits to be kept.
pub(in crate::app) const TRIAL_TIME: Duration = Duration::from_secs(15);
/// Shows this close to the last hide are one layout pass, hidden as one.
const COALESCE: Duration = Duration::from_millis(250);
/// A show this soon after the last pass is Explorer answering the hide.
const FIGHT_GAP: Duration = Duration::from_secs(1);
/// How long Explorer may answer every hide at once before Hexway stops.
const GIVE_UP_AFTER: Duration = Duration::from_secs(10);

/// Where the takeover stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum TakeoverPhase {
    /// Hexway runs beside the Windows taskbar.
    #[default]
    Beside,
    /// The taskbar hid and comes back at `until` unless kept; `updated` when
    /// a Windows feature update asks again.
    Trial { until: Duration, updated: bool },
    /// The person kept Hexway as the taskbar.
    Kept,
}

/// What the clock asks of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum TrialStep {
    None,
    /// The countdown shows these seconds.
    Countdown(u32),
    /// No answer came: the taskbar comes back.
    RanOut,
}

impl TakeoverPhase {
    /// A trial starting at `now`.
    pub(in crate::app) fn trial(now: Duration, updated: bool) -> TakeoverPhase {
        TakeoverPhase::Trial { until: now + TRIAL_TIME, updated }
    }

    /// Whether Hexway holds the taskbar's place: on trial or kept.
    pub(in crate::app) fn holds(self) -> bool {
        self != TakeoverPhase::Beside
    }

    /// The clock moved to `now`.
    pub(in crate::app) fn tick(self, now: Duration) -> TrialStep {
        match self {
            TakeoverPhase::Trial { until, .. } if now >= until => TrialStep::RanOut,
            TakeoverPhase::Trial { until, .. } => {
                TrialStep::Countdown(until.saturating_sub(now).as_secs_f32().ceil() as u32)
            }
            _ => TrialStep::None,
        }
    }

    /// The person kept it: a trial becomes kept. Returns whether one waited.
    pub(in crate::app) fn keep(&mut self) -> bool {
        let waited = matches!(self, TakeoverPhase::Trial { .. });
        if waited {
            *self = TakeoverPhase::Kept;
        }
        waited
    }
}

/// What to do when Explorer shows its taskbar again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum RehideStep {
    /// Hide it again; `new_pass` when this show starts a layout pass of its
    /// own, after which the bars re-dock.
    Hide { new_pass: bool },
    /// Explorer has shown it again at once after every hide for too long:
    /// stop hiding it.
    GiveUp,
}

/// Explorer showing its taskbar again, as layout passes. Every docked app,
/// screen change or bar of Hexway's re-docking makes Explorer show its
/// hidden taskbar once per pass: that is hidden again, never counted
/// against the takeover. Only passes that follow each other at once for
/// `GIVE_UP_AFTER` are a fight Hexway stops.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct RehideWatch {
    /// When the current layout pass began.
    pass_at: Option<Duration>,
    /// When the passes began following each other at once.
    fight_since: Option<Duration>,
}

impl RehideWatch {
    /// Explorer showed its taskbar at `now`.
    pub(in crate::app) fn shown(&mut self, now: Duration) -> RehideStep {
        let since_pass = self.pass_at.map(|at| now.saturating_sub(at));
        match since_pass {
            Some(gap) if gap < COALESCE => return RehideStep::Hide { new_pass: false },
            Some(gap) if gap < FIGHT_GAP => {
                let began = self.fight_since.get_or_insert(self.pass_at.unwrap_or(now));
                if now.saturating_sub(*began) >= GIVE_UP_AFTER {
                    return RehideStep::GiveUp;
                }
            }
            _ => self.fight_since = None,
        }
        self.pass_at = Some(now);
        RehideStep::Hide { new_pass: true }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RehideStep, RehideWatch, TakeoverPhase, TrialStep};
    use std::time::Duration;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn a_trial_counts_down_and_runs_out_into_the_windows_taskbar() {
        let trial = TakeoverPhase::trial(10 * SECOND, false);
        assert!(trial.holds());
        assert_eq!(trial.tick(10 * SECOND), TrialStep::Countdown(15));
        assert_eq!(trial.tick(Duration::from_millis(24_100)), TrialStep::Countdown(1));
        assert_eq!(trial.tick(25 * SECOND), TrialStep::RanOut);
        assert_eq!(TakeoverPhase::Kept.tick(99 * SECOND), TrialStep::None);
        assert_eq!(TakeoverPhase::Beside.tick(99 * SECOND), TrialStep::None);
        assert!(!TakeoverPhase::Beside.holds());
    }

    #[test]
    fn keep_ends_only_a_trial() {
        let mut trial = TakeoverPhase::trial(SECOND, true);
        assert!(trial.keep());
        assert_eq!(trial, TakeoverPhase::Kept);
        assert!(!trial.keep(), "kept twice");
        let mut beside = TakeoverPhase::Beside;
        assert!(!beside.keep());
        assert_eq!(beside, TakeoverPhase::Beside, "keep never takes over");
    }

    /// Feed shows at `times` in milliseconds; returns the steps.
    fn feed(times: &[u64]) -> Vec<RehideStep> {
        let mut watch = RehideWatch::default();
        times.iter().map(|at| watch.shown(Duration::from_millis(*at))).collect()
    }

    #[test]
    fn a_burst_of_shows_in_one_layout_pass_is_hidden_as_one() {
        assert_eq!(
            feed(&[0, 40, 200, 5000]),
            [
                RehideStep::Hide { new_pass: true },
                RehideStep::Hide { new_pass: false },
                RehideStep::Hide { new_pass: false },
                RehideStep::Hide { new_pass: true },
            ]
        );
    }

    #[test]
    fn ordinary_appbar_activity_never_gives_up() {
        // An app's NEW, SETAUTOHIDEBAREX on and off, REMOVE, then NEW,
        // QUERYPOS, SETPOS, REMOVE: each a layout pass, close together.
        let repro = [0, 60, 180, 420, 700, 950, 1300, 1650, 2000, 2400, 2800];
        assert!(feed(&repro).iter().all(|step| *step != RehideStep::GiveUp));
        // The same, again and again, with the bars re-docking between.
        let mut repeated = Vec::new();
        for round in 0..30u64 {
            repeated.extend(repro.iter().map(|at| round * 4000 + at));
        }
        assert!(feed(&repeated).iter().all(|step| *step != RehideStep::GiveUp));
        // A pass every few seconds for an hour.
        let slow: Vec<u64> = (0..1200).map(|pass| pass * 3000).collect();
        assert!(feed(&slow).iter().all(|step| *step != RehideStep::GiveUp));
    }

    #[test]
    fn explorer_answering_every_hide_at_once_for_ten_seconds_is_a_fight() {
        let fight: Vec<u64> = (0..40).map(|pass| pass * 300).collect();
        let steps = feed(&fight);
        let given_up = steps.iter().position(|step| *step == RehideStep::GiveUp).expect("gives up");
        assert_eq!(fight[given_up], 10_200, "after 10 s of it, not before");
        assert!(steps[..given_up].iter().all(|step| matches!(step, RehideStep::Hide { .. })));
    }
}
