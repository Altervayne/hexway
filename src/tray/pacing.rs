//! When the tray thread hands its model to the bar. The newest state goes at
//! most every 250 ms, so a burst of messages costs one repaint; a change of
//! picture alone at most every 250 ms, or once a second on energy saver, so
//! an icon that animates steps at most four times a second, or once. Right
//! after the role is taken the apps re-add their icons in a burst: nothing
//! goes until 300 ms pass with no new change, or 2 s after the take, so the
//! tray appears whole rather than one icon at a time. Times are milliseconds
//! on whatever clock the caller keeps.

// -- Crate Imports --
use super::model::Change;

/// The least time between two hand-overs of a change of structure, and of a
/// picture alone, normally and on energy saver.
pub(crate) const STRUCTURE_INTERVAL: u64 = 250;
pub(crate) const PICTURE_INTERVAL: u64 = 250;
pub(crate) const CALM_PICTURE_INTERVAL: u64 = 1000;
/// How long the re-adds after a take must stay quiet, and the longest the
/// first hand-over waits.
pub(crate) const SETTLE_QUIET: u64 = 300;
pub(crate) const SETTLE_LONGEST: u64 = 2000;

/// What the tray thread does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PaceStep {
    /// Hand the model over now.
    Publish,
    /// Look again after this many milliseconds.
    WaitFor(u64),
    /// Nothing waits.
    Idle,
}

/// The pacing of hand-overs.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PublishPacer {
    last: Option<u64>,
    pending: Option<Change>,
    calm: bool,
    /// From a take until the first hand-over: when it began, and the last
    /// change since.
    settling: Option<(u64, u64)>,
}

impl PublishPacer {
    /// Energy saver began or ended.
    pub(crate) fn set_calm(&mut self, calm: bool) {
        self.calm = calm;
    }

    /// The role was taken at `now`: hold the first hand-over until the
    /// re-adds settle.
    pub(crate) fn settle_from(&mut self, now: u64) {
        self.settling = Some((now, now));
    }

    /// The model changed at `now`.
    pub(crate) fn note(&mut self, change: Change, now: u64) -> PaceStep {
        self.pending = self.pending.max(Some(change));
        if let Some((began, _)) = self.settling {
            self.settling = Some((began, now));
        }
        self.step(now)
    }

    /// What to do at `now`: called after a change and when a wait ends.
    pub(crate) fn step(&mut self, now: u64) -> PaceStep {
        if let Some((began, last_change)) = self.settling {
            let quiet_at = last_change + SETTLE_QUIET;
            let latest = began + SETTLE_LONGEST;
            if now < quiet_at && now < latest {
                return PaceStep::WaitFor(quiet_at.min(latest) - now);
            }
            self.settling = None;
            self.pending = None;
            self.last = Some(now);
            return PaceStep::Publish;
        }
        let Some(pending) = self.pending else {
            return PaceStep::Idle;
        };
        let interval = match pending {
            Change::Structure => STRUCTURE_INTERVAL,
            Change::Picture if self.calm => CALM_PICTURE_INTERVAL,
            Change::Picture => PICTURE_INTERVAL,
        };
        match self.last {
            Some(last) if now < last + interval => PaceStep::WaitFor(last + interval - now),
            _ => {
                self.pending = None;
                self.last = Some(now);
                PaceStep::Publish
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CALM_PICTURE_INTERVAL, PaceStep, PublishPacer, SETTLE_LONGEST};
    use crate::tray::model::Change;

    #[test]
    fn the_first_change_goes_at_once_and_a_burst_after_it_waits_out_the_interval() {
        let mut pacer = PublishPacer::default();
        assert_eq!(pacer.step(0), PaceStep::Idle);
        assert_eq!(pacer.note(Change::Structure, 1000), PaceStep::Publish);
        assert_eq!(pacer.note(Change::Structure, 1010), PaceStep::WaitFor(240));
        assert_eq!(pacer.note(Change::Picture, 1100), PaceStep::WaitFor(150));
        assert_eq!(pacer.step(1249), PaceStep::WaitFor(1));
        assert_eq!(pacer.step(1250), PaceStep::Publish);
        assert_eq!(pacer.step(1300), PaceStep::Idle, "one hand-over for the whole burst");
    }

    #[test]
    fn an_animated_icon_steps_four_times_a_second_or_once_on_energy_saver() {
        let count = |calm: bool| {
            let mut pacer = PublishPacer::default();
            pacer.set_calm(calm);
            let mut published = 0;
            for now in (0..1000).step_by(10) {
                if pacer.note(Change::Picture, now) == PaceStep::Publish {
                    published += 1;
                }
            }
            published
        };
        assert_eq!(count(false), 4);
        assert_eq!(count(true), 1);
        let mut calm = PublishPacer::default();
        calm.set_calm(true);
        assert_eq!(calm.note(Change::Picture, 0), PaceStep::Publish);
        assert_eq!(calm.note(Change::Structure, 10), PaceStep::WaitFor(240), "a new icon never waits a second");
        assert_eq!(calm.step(250), PaceStep::Publish);
        assert_eq!(calm.note(Change::Picture, 300), PaceStep::WaitFor(CALM_PICTURE_INTERVAL - 50));
    }

    #[test]
    fn after_a_take_the_tray_waits_for_the_re_adds_to_settle() {
        let mut pacer = PublishPacer::default();
        pacer.settle_from(0);
        assert_eq!(pacer.note(Change::Structure, 100), PaceStep::WaitFor(300));
        assert_eq!(pacer.note(Change::Structure, 350), PaceStep::WaitFor(300));
        assert_eq!(pacer.step(649), PaceStep::WaitFor(1));
        assert_eq!(pacer.step(650), PaceStep::Publish);
        assert_eq!(pacer.step(700), PaceStep::Idle);
    }

    #[test]
    fn a_steady_stream_of_re_adds_still_shows_after_two_seconds() {
        let mut pacer = PublishPacer::default();
        pacer.settle_from(0);
        let mut first = None;
        for now in (0..3000).step_by(100) {
            if pacer.note(Change::Structure, now) == PaceStep::Publish && first.is_none() {
                first = Some(now);
            }
        }
        assert_eq!(first, Some(SETTLE_LONGEST));
        let mut quiet = PublishPacer::default();
        quiet.settle_from(0);
        assert_eq!(quiet.step(10), PaceStep::WaitFor(290), "nothing re-added: shown after the quiet");
        assert_eq!(quiet.step(300), PaceStep::Publish);
    }
}
