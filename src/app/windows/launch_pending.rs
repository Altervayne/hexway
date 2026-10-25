//! Launches from window buttons still waiting for their app. A button shows
//! its launch as starting until a window of its app reaches the button, from
//! whatever process (a program that hands its launch to a running copy of
//! itself, as File Explorer and browsers do, opens its window from that one),
//! until a short grace after the process the launch started ends (a launcher
//! stub that starts the real app and exits leaves it time to show), at once
//! when the launch failed, and at the latest when the wait runs out. A
//! launch waiting never swallows a click: only the second click of a
//! double-click on the button opens nothing more.

// -- Std Imports --
use std::time::{Duration, Instant};

/// How long a launch shows as starting while its window is awaited.
pub(in crate::app) const PENDING_WAIT: Duration = Duration::from_secs(15);
/// How long a launch still waits once the process it started has ended.
pub(in crate::app) const END_GRACE: Duration = Duration::from_secs(5);

/// One launch waiting: its button, its own serial, when it began, and when
/// its process ended.
#[derive(Clone, Copy, Debug)]
struct Launch {
    key: u64,
    serial: u64,
    at: Instant,
    ended: Option<Instant>,
}

impl Launch {
    fn waits(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.at) < PENDING_WAIT
            && self.ended.is_none_or(|ended| now.saturating_duration_since(ended) < END_GRACE)
    }

    fn ends_at(&self) -> Instant {
        let waited = self.at + PENDING_WAIT;
        self.ended.map_or(waited, |ended| waited.min(ended + END_GRACE))
    }
}

/// The launches waiting, by the key of the button they came from. Each
/// launch has a serial, so what an older launch's process does never moves a
/// newer launch from the same button.
#[derive(Clone, Debug, Default)]
pub(in crate::app) struct PendingLaunches {
    launches: Vec<Launch>,
    last_serial: u64,
}

impl PendingLaunches {
    /// A launch from the button `key` began at `now`, replacing any before it.
    /// Returns its serial.
    pub(in crate::app) fn note(&mut self, key: u64, now: Instant) -> u64 {
        self.last_serial += 1;
        let serial = self.last_serial;
        self.launches.retain(|launch| launch.key != key);
        self.launches.push(Launch { key, serial, at: now, ended: None });
        serial
    }

    /// Whether the button `key` shows a launch as starting at `now`.
    pub(in crate::app) fn is_pending(&self, key: u64, now: Instant) -> bool {
        self.launches.iter().any(|launch| launch.key == key && launch.waits(now))
    }

    /// Whether a launch from the button `key` began within `double_click`
    /// before `now`.
    pub(in crate::app) fn just_launched(&self, key: u64, now: Instant, double_click: Duration) -> bool {
        self.launches
            .iter()
            .any(|launch| launch.key == key && now.saturating_duration_since(launch.at) <= double_click)
    }

    /// End the launches that stopped waiting by `now` and those whose button
    /// shows empty no more (`filled`). Returns whether any ended.
    pub(in crate::app) fn settle(&mut self, now: Instant, filled: impl Fn(u64) -> bool) -> bool {
        let before = self.launches.len();
        self.launches.retain(|launch| launch.waits(now) && !filled(launch.key));
        self.launches.len() != before
    }

    /// The process the launch `serial` from `key` started ended at `now`:
    /// that launch waits a grace more. Returns whether it was waiting.
    pub(in crate::app) fn process_ended(&mut self, (key, serial): (u64, u64), now: Instant) -> bool {
        let found = self.launches.iter_mut().find(|launch| launch.key == key && launch.serial == serial);
        let Some(launch) = found else {
            return false;
        };
        launch.ended.get_or_insert(now);
        true
    }

    /// The launch `serial` from `key` failed: it ends at once. Returns
    /// whether it was waiting.
    pub(in crate::app) fn failed(&mut self, (key, serial): (u64, u64)) -> bool {
        let before = self.launches.len();
        self.launches.retain(|launch| launch.key != key || launch.serial != serial);
        self.launches.len() != before
    }

    /// End every launch: a window of a process one of them started appeared.
    pub(in crate::app) fn clear(&mut self) {
        self.launches.clear();
    }

    /// When the next launch still waiting stops waiting, if any.
    pub(in crate::app) fn next_end(&self) -> Option<Instant> {
        self.launches.iter().map(Launch::ends_at).min()
    }
}

/// Whether some bar shows the button `key` with no window: its launch still
/// has a button to wait on. A key no bar shows has none.
pub(in crate::app) fn shows_empty<'slots>(
    mut slots: impl Iterator<Item = &'slots super::grouping::ListSlot>,
    key: u64,
) -> bool {
    slots.any(|slot| slot.key == key && slot.windows.is_empty())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{END_GRACE, PENDING_WAIT, PendingLaunches, shows_empty};
    use crate::app::windows::grouping::ListSlot;
    use std::time::{Duration, Instant};

    const DOUBLE_CLICK: Duration = Duration::from_millis(500);

    #[test]
    fn a_launch_ends_when_a_window_of_its_app_reaches_its_button_from_any_process() {
        let start = Instant::now();
        let mut launches = PendingLaunches::default();
        launches.note(7, start);
        launches.note(8, start);
        assert!(!launches.settle(start, |_| false));
        assert!(launches.is_pending(7, start));
        // File Explorer's window came from the shell's own process, not the
        // one the launch started; it still fills the pin's button.
        assert!(launches.settle(start + Duration::from_millis(300), |key| key == 7));
        assert!(!launches.is_pending(7, start));
        assert!(launches.is_pending(8, start));
    }

    #[test]
    fn a_launch_whose_process_ended_waits_a_grace_and_a_failed_one_ends_at_once() {
        let start = Instant::now();
        let mut launches = PendingLaunches::default();
        let seven = launches.note(7, start);
        let eight = launches.note(8, start);
        let exited = start + Duration::from_secs(1);
        assert!(launches.process_ended((7, seven), exited));
        assert!(launches.is_pending(7, exited + END_GRACE - Duration::from_millis(1)), "a stub's app may still show");
        assert!(!launches.is_pending(7, exited + END_GRACE), "the grace is over");
        assert_eq!(launches.next_end(), Some(exited + END_GRACE));
        assert!(launches.failed((8, eight)));
        assert!(!launches.is_pending(8, start), "a failed launch ends at once");
        assert!(!launches.failed((8, eight)), "ended once");
        assert!(!launches.process_ended((9, eight), exited), "no such launch");
    }

    #[test]
    fn an_older_launch_s_process_never_moves_a_newer_launch_from_the_same_button() {
        let start = Instant::now();
        let mut launches = PendingLaunches::default();
        let first = launches.note(7, start);
        let second = launches.note(7, start + Duration::from_secs(1));
        assert_ne!(first, second);
        let late = start + Duration::from_secs(2);
        assert!(!launches.process_ended((7, first), late), "the first launch's stub ended");
        assert!(!launches.failed((7, first)));
        assert!(launches.is_pending(7, late + END_GRACE), "the second still waits its whole time");
        assert!(launches.process_ended((7, second), late));
        assert!(!launches.is_pending(7, late + END_GRACE));
    }

    #[test]
    fn a_launch_never_waits_past_the_wait_grace_or_not() {
        let start = Instant::now();
        let mut launches = PendingLaunches::default();
        let eight = launches.note(8, start);
        assert_eq!(launches.next_end(), Some(start + PENDING_WAIT));
        assert!(launches.is_pending(8, start + PENDING_WAIT - Duration::from_millis(1)));
        assert!(!launches.is_pending(8, start + PENDING_WAIT), "the wait is bounded");
        launches.process_ended((8, eight), start + PENDING_WAIT - Duration::from_secs(1));
        assert_eq!(launches.next_end(), Some(start + PENDING_WAIT), "a grace never stretches the wait");
        assert!(launches.settle(start + PENDING_WAIT, |_| false));
        assert_eq!(launches.next_end(), None);
    }

    #[test]
    fn only_a_double_clicks_second_click_meets_a_launch_as_just_made() {
        let start = Instant::now();
        let mut launches = PendingLaunches::default();
        launches.note(7, start);
        assert!(launches.just_launched(7, start + Duration::from_millis(200), DOUBLE_CLICK));
        let later = start + Duration::from_secs(2);
        assert!(launches.is_pending(7, later), "still waiting for its window");
        assert!(!launches.just_launched(7, later, DOUBLE_CLICK), "a later click is not lost");
        assert!(!launches.just_launched(9, start, DOUBLE_CLICK));
    }

    #[test]
    fn a_launch_whose_button_no_bar_shows_empty_has_nothing_to_wait_on() {
        let empty = ListSlot { key: 7, pin: Some(0), windows: Vec::new() };
        let filled = ListSlot { key: 8, pin: Some(1), windows: vec![42] };
        let slots = [empty, filled];
        assert!(shows_empty(slots.iter(), 7));
        assert!(!shows_empty(slots.iter(), 8), "a window reached it");
        assert!(!shows_empty(slots.iter(), 9), "no bar shows it: pins hidden, or gone");
    }
}
