//! When the icon pack is saved: `QUIET_BEFORE_SAVE` after its last change,
//! and never sooner than `SAVE_SPACING` after the last try, so a start that
//! stores icons one by one writes the file once. A save that failed keeps
//! the change due, and is tried again a spacing later; nothing waits on it.
//! Every moment is handed in, so the schedule runs on any clock.

// -- Std Imports --
use std::time::{Duration, Instant};

/// How long the pack must go unchanged before it is saved.
pub(super) const QUIET_BEFORE_SAVE: Duration = Duration::from_secs(5);
/// The least time between two tries.
pub(super) const SAVE_SPACING: Duration = Duration::from_secs(60);

#[derive(Default)]
pub(super) struct SaveSchedule {
    /// The last change not yet saved.
    changed_at: Option<Instant>,
    /// The last try, whether it saved or failed.
    tried_at: Option<Instant>,
}

impl SaveSchedule {
    /// The pack changed at `now`.
    pub(super) fn changed(&mut self, now: Instant) {
        self.changed_at = Some(now);
    }

    /// When the next save is due, or `None` when nothing waits to be saved.
    fn due_at(&self) -> Option<Instant> {
        let quiet = self.changed_at? + QUIET_BEFORE_SAVE;
        Some(self.tried_at.map_or(quiet, |tried| quiet.max(tried + SAVE_SPACING)))
    }

    /// Whether a save is due at `now`.
    pub(super) fn is_due(&self, now: Instant) -> bool {
        self.due_at().is_some_and(|due| due <= now)
    }

    /// How long from `now` until the next save is due, or `None` when
    /// nothing waits to be saved.
    pub(super) fn wait(&self, now: Instant) -> Option<Duration> {
        self.due_at().map(|due| due.saturating_duration_since(now))
    }

    /// The pack was saved at `now`.
    pub(super) fn saved(&mut self, now: Instant) {
        self.changed_at = None;
        self.tried_at = Some(now);
    }

    /// A save failed at `now`; the change stays due.
    pub(super) fn failed(&mut self, now: Instant) {
        self.tried_at = Some(now);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{QUIET_BEFORE_SAVE, SAVE_SPACING, SaveSchedule};
    use std::time::{Duration, Instant};

    #[test]
    fn a_save_waits_for_quiet_after_the_last_change() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut schedule = SaveSchedule::default();
        assert_eq!(QUIET_BEFORE_SAVE, Duration::from_secs(5));
        assert_eq!(schedule.wait(start), None, "nothing to save");
        schedule.changed(start);
        assert!(!schedule.is_due(at(4)));
        assert_eq!(schedule.wait(at(4)), Some(Duration::from_secs(1)));
        schedule.changed(at(4));
        assert!(!schedule.is_due(at(5)), "a later change pushes the save back");
        assert!(schedule.is_due(at(9)));
        schedule.saved(at(9));
        assert_eq!(schedule.wait(at(9)), None);
    }

    #[test]
    fn two_saves_are_a_minute_apart_at_least() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut schedule = SaveSchedule::default();
        assert_eq!(SAVE_SPACING, Duration::from_secs(60));
        schedule.changed(start);
        schedule.saved(at(5));
        schedule.changed(at(10));
        assert!(!schedule.is_due(at(15)), "quiet, but too soon after the last save");
        assert_eq!(schedule.wait(at(15)), Some(Duration::from_secs(50)));
        assert!(schedule.is_due(at(65)));
    }

    #[test]
    fn a_failed_save_stays_due_and_is_tried_again_a_spacing_later() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut schedule = SaveSchedule::default();
        schedule.changed(start);
        schedule.failed(at(5));
        assert!(!schedule.is_due(at(6)), "never tried again at once");
        assert!(schedule.is_due(at(65)), "the change was kept");
    }
}
