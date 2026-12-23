//! Whether Hexway's tray window stays first around the probe icon, so the
//! probe is judged only on calls shell32 sent to it. Explorer raises its own
//! tray window again shortly after a take, and the tray raises Hexway's back
//! once its hook hears it; a call between the two goes to Explorer's tray.
//! Before the probe, a bounded wait for first place to settle: first, with
//! no demotion for a quiet span. During it, a watch that reads first place
//! before each counted call and after the last, and the demotions the tray
//! counted meanwhile.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::taskbar_state::hexway_tray_first;
use crate::platform::sent_rest::rest_answering_sent;
use crate::platform::tray::demotions_so_far;
use crate::tray::ProbePlace;

/// How long Hexway's tray window stays first with no demotion before the
/// probe goes, the longest the wait for that lasts, and how often it looks.
const QUIET: Duration = Duration::from_millis(150);
const SETTLE_BOUND: Duration = Duration::from_millis(1500);
const SETTLE_POLL: Duration = Duration::from_millis(25);
/// How long a probe that did not read as sent waits before its last look,
/// so a demotion the tray has yet to hear is counted.
const TRAIL: Duration = Duration::from_millis(50);

/// Where the wait for first place stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SettleStep {
    Settled,
    Waiting,
    Unsettled,
}

/// The step of the wait, Hexway's tray window being `first` now, with no
/// demotion and first throughout the last `quiet`, after `waited` in all.
fn settle_step(first: bool, quiet: Duration, waited: Duration) -> SettleStep {
    if first && quiet >= QUIET {
        SettleStep::Settled
    } else if waited >= SETTLE_BOUND {
        SettleStep::Unsettled
    } else {
        SettleStep::Waiting
    }
}

/// Wait, at most `SETTLE_BOUND`, for Hexway's tray window to stay first
/// with no demotion for `QUIET`. Returns whether it did. The rest answers
/// what is sent to this thread meanwhile.
pub(super) fn await_settled_first() -> bool {
    let began = Instant::now();
    let (mut quiet_since, mut seen) = (began, demotions_so_far());
    loop {
        let (first, count) = (hexway_tray_first(), demotions_so_far());
        if !first || count != seen {
            (quiet_since, seen) = (Instant::now(), count);
        }
        match settle_step(first, quiet_since.elapsed(), began.elapsed()) {
            SettleStep::Settled => return true,
            SettleStep::Unsettled => return false,
            SettleStep::Waiting => rest_answering_sent(SETTLE_POLL.min(SETTLE_BOUND.saturating_sub(began.elapsed()))),
        }
    }
}

/// The place `kept` throughout, `before` and `after` demotions counted at
/// the probe's two ends.
fn place_of(kept: bool, before: u32, after: u32) -> ProbePlace {
    if kept && before == after { ProbePlace::Held } else { ProbePlace::Lost }
}

/// The watch on first place through one probe.
pub(super) struct PlaceWatch {
    demotions: u32,
    kept: bool,
}

impl PlaceWatch {
    pub(super) fn start() -> PlaceWatch {
        PlaceWatch { demotions: demotions_so_far(), kept: true }
    }

    /// Read first place before a call.
    pub(super) fn look(&mut self) {
        self.kept &= hexway_tray_first();
    }

    /// The place through the probe, after `TRAIL` first when `trail`.
    pub(super) fn end(mut self, trail: bool) -> ProbePlace {
        if trail {
            rest_answering_sent(TRAIL);
        }
        self.look();
        place_of(self.kept, self.demotions, demotions_so_far())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{QUIET, SETTLE_BOUND, SettleStep, place_of, settle_step};
    use crate::tray::ProbePlace;
    use std::time::Duration;

    #[test]
    fn first_place_settles_once_first_and_quiet_and_gives_up_at_the_bound() {
        let short = QUIET - Duration::from_millis(1);
        assert_eq!(settle_step(true, QUIET, QUIET), SettleStep::Settled);
        assert_eq!(settle_step(true, QUIET, SETTLE_BOUND * 2), SettleStep::Settled, "settled at the bound still goes");
        assert_eq!(settle_step(true, short, short), SettleStep::Waiting, "a demotion came too recently");
        assert_eq!(settle_step(false, QUIET, QUIET), SettleStep::Waiting, "Explorer's tray is first");
        assert_eq!(settle_step(false, Duration::ZERO, SETTLE_BOUND), SettleStep::Unsettled, "never settles");
        assert_eq!(settle_step(true, short, SETTLE_BOUND), SettleStep::Unsettled);
    }

    #[test]
    fn the_place_holds_only_when_first_throughout_with_no_demotion_counted() {
        assert_eq!(place_of(true, 4, 4), ProbePlace::Held);
        assert_eq!(place_of(true, 4, 5), ProbePlace::Lost, "demoted and raised back during the probe");
        assert_eq!(place_of(false, 4, 4), ProbePlace::Lost, "not first before a call");
    }
}
