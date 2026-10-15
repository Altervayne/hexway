//! When the tray thread hands its badge book to the bar. A window's first
//! badge goes at once; after that the newest book goes at most every
//! 250 ms, or once a second on energy saver, so a progress that moves on
//! every byte costs a few repaints a second. An overlay change goes at most
//! four times a second whatever came before it, so an app that flips its
//! overlay cannot make the bar repaint faster, and a window's first badge
//! waits for that too. Times are milliseconds on whatever clock the caller
//! keeps.

// -- Crate Imports --
use super::badges::BadgeChange;
use super::pacing::PaceStep;

/// The least time between two hand-overs, normally and on energy saver.
pub(crate) const BADGE_INTERVAL: u64 = 250;
pub(crate) const CALM_BADGE_INTERVAL: u64 = 1000;
/// The least time between two hand-overs carrying an overlay change.
pub(crate) const OVERLAY_INTERVAL: u64 = 250;

/// The pacing of badge hand-overs.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct BadgePacer {
    last: Option<u64>,
    last_overlay: Option<u64>,
    pending: Option<BadgeChange>,
    calm: bool,
}

impl BadgePacer {
    /// Energy saver began or ended.
    pub(crate) fn set_calm(&mut self, calm: bool) {
        self.calm = calm;
    }

    /// The book changed at `now`.
    pub(crate) fn note(&mut self, change: BadgeChange, now: u64) -> PaceStep {
        let pending = self.pending.unwrap_or_default();
        self.pending = Some(BadgeChange { born: pending.born || change.born, overlay: pending.overlay || change.overlay });
        self.step(now)
    }

    /// What to do at `now`: called after a change and when a wait ends.
    pub(crate) fn step(&mut self, now: u64) -> PaceStep {
        let Some(pending) = self.pending else {
            return PaceStep::Idle;
        };
        let interval = if self.calm { CALM_BADGE_INTERVAL } else { BADGE_INTERVAL };
        let mut due = match self.last {
            Some(last) if !pending.born => last + interval,
            _ => now,
        };
        if pending.overlay {
            if let Some(last_overlay) = self.last_overlay {
                due = due.max(last_overlay + OVERLAY_INTERVAL);
            }
        }
        if now < due {
            return PaceStep::WaitFor(due - now);
        }
        self.pending = None;
        self.last = Some(now);
        if pending.overlay {
            self.last_overlay = Some(now);
        }
        PaceStep::Publish
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BadgePacer, CALM_BADGE_INTERVAL};
    use crate::tray::badges::BadgeChange;
    use crate::tray::pacing::PaceStep;

    const BORN: BadgeChange = BadgeChange { born: true, overlay: false };
    const MOVED: BadgeChange = BadgeChange { born: false, overlay: false };
    const OVERLAY: BadgeChange = BadgeChange { born: false, overlay: true };

    #[test]
    fn a_window_s_first_badge_goes_at_once_and_later_ones_every_250_ms_newest_winning() {
        let mut pacer = BadgePacer::default();
        assert_eq!(pacer.step(0), PaceStep::Idle);
        assert_eq!(pacer.note(BORN, 1000), PaceStep::Publish);
        assert_eq!(pacer.note(MOVED, 1010), PaceStep::WaitFor(240));
        assert_eq!(pacer.note(MOVED, 1100), PaceStep::WaitFor(150));
        assert_eq!(pacer.note(BORN, 1120), PaceStep::Publish, "another window's first badge never waits");
        assert_eq!(pacer.step(1121), PaceStep::Idle, "the burst went with it");
        assert_eq!(pacer.note(MOVED, 1200), PaceStep::WaitFor(170));
        assert_eq!(pacer.step(1370), PaceStep::Publish);
    }

    #[test]
    fn a_progress_flood_publishes_four_times_a_second_or_once_on_energy_saver() {
        let count = |calm: bool| {
            let mut pacer = BadgePacer::default();
            pacer.set_calm(calm);
            let mut published = 0;
            for now in (0..1000).step_by(5) {
                if pacer.note(MOVED, now) == PaceStep::Publish {
                    published += 1;
                }
            }
            published
        };
        assert_eq!(count(false), 4);
        assert_eq!(count(true), 1);
        let mut calm = BadgePacer::default();
        calm.set_calm(true);
        assert_eq!(calm.note(MOVED, 0), PaceStep::Publish);
        assert_eq!(calm.note(MOVED, 10), PaceStep::WaitFor(CALM_BADGE_INTERVAL - 10));
    }

    #[test]
    fn only_a_publish_that_carried_an_overlay_holds_the_next_overlay() {
        let mut pacer = BadgePacer::default();
        assert_eq!(pacer.note(BORN, 0), PaceStep::Publish, "a first progress, no overlay");
        assert_eq!(pacer.note(BadgeChange { born: true, overlay: true }, 10), PaceStep::Publish, "the first overlay goes at once");
        assert_eq!(pacer.note(BadgeChange { born: true, overlay: true }, 20), PaceStep::WaitFor(240), "the next waits on it");
    }

    #[test]
    fn overlays_go_at_most_four_times_a_second_even_as_first_badges() {
        let mut pacer = BadgePacer::default();
        assert_eq!(pacer.note(BadgeChange { born: true, overlay: true }, 0), PaceStep::Publish);
        assert_eq!(pacer.note(BadgeChange { born: true, overlay: true }, 50), PaceStep::WaitFor(200));
        assert_eq!(pacer.step(250), PaceStep::Publish);
        assert_eq!(pacer.note(BORN, 260), PaceStep::Publish, "a first progress is not held by the overlay cap");
        assert_eq!(pacer.note(OVERLAY, 270), PaceStep::WaitFor(240));
        let mut flips = BadgePacer::default();
        let published = (0..1000).step_by(10).filter(|now| flips.note(OVERLAY, *now) == PaceStep::Publish).count();
        assert_eq!(published, 4);
    }
}
