//! The take's wait for Explorer to release the taskbar's strip once it is
//! told auto-hide: a taskbar window hidden before Explorer let its strip go
//! can keep reserving it, and the bars on that edge then negotiate their
//! bands above a strip nobody sees. The wait looks at once and ends at once
//! when no shown taskbar window holds its strip, else looks again every
//! 50 ms until none does or 750 ms have passed. Where a bar of Hexway's
//! stands on the taskbar's edge, the work area keeps that bar's band left
//! out until it renegotiates, so the shell's answer to the bar's own query
//! tells the release, the moment Explorer lets go and before its taskbar
//! slides away; elsewhere the work area does. Explorer sends the bars
//! `ABN_*` notifications while it lays out and waits for their answers, so
//! the wait rests answering what is sent, never with a plain sleep.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::taskbar_report::taskbar_strip_held;
use crate::platform::appbar::AppbarReservation;
use crate::platform::appbar_negotiation::BandReading;
use crate::platform::sent_rest::rest_answering_sent;

/// The longest the take waits for the strip.
pub const RELEASE_BOUND: Duration = Duration::from_millis(750);
/// How often the wait looks again when nothing is sent meanwhile.
const RELEASE_POLL: Duration = Duration::from_millis(50);

/// How the wait for the taskbar's strip ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskbarRelease {
    /// No shown taskbar window held its strip: nothing was waited for.
    NothingHeld,
    /// Every strip was released after this long.
    Released(Duration),
    /// A strip was still held at the bound.
    StillHeld(Duration),
}

/// What the wait reads and does, so it runs on a fake clock.
pub(super) trait ReleaseHands {
    /// The time since the wait began.
    fn elapsed(&self) -> Duration;
    /// Whether a shown taskbar window holds its strip now.
    fn strip_held(&mut self) -> bool;
    /// Rest until a message is sent to this thread or `limit` passes,
    /// servicing what was sent.
    fn rest(&mut self, limit: Duration);
}

/// Look at once, then after every rest, until no strip is held or `bound`
/// has passed; a rest never runs past the bound.
pub(super) fn release_wait_with(hands: &mut impl ReleaseHands, bound: Duration, poll: Duration) -> TaskbarRelease {
    if !hands.strip_held() {
        return TaskbarRelease::NothingHeld;
    }
    loop {
        let waited = hands.elapsed();
        if waited >= bound {
            return TaskbarRelease::StillHeld(waited);
        }
        hands.rest(poll.min(bound - waited));
        if !hands.strip_held() {
            return TaskbarRelease::Released(hands.elapsed());
        }
    }
}

/// Wait for Explorer to release every strip of its taskbar, at most
/// `RELEASE_BOUND`, `bars` being Hexway's docked bars: on a screen where one
/// stands on the taskbar's edge, the shell's answer to its query says the
/// strip is released. UI thread.
pub fn await_taskbar_release(bars: &[&AppbarReservation]) -> TaskbarRelease {
    release_wait_with(&mut SystemReleaseHands { began: Instant::now(), bars }, RELEASE_BOUND, RELEASE_POLL)
}

/// The wait's hands on this thread's own queue, the real taskbar and
/// Hexway's bars.
struct SystemReleaseHands<'a> {
    began: Instant,
    bars: &'a [&'a AppbarReservation],
}

impl ReleaseHands for SystemReleaseHands<'_> {
    fn elapsed(&self) -> Duration {
        self.began.elapsed()
    }

    fn strip_held(&mut self) -> bool {
        let bands: Vec<BandReading> = self.bars.iter().filter_map(|bar| bar.band_reading()).collect();
        taskbar_strip_held(&bands)
    }

    fn rest(&mut self, limit: Duration) {
        rest_answering_sent(limit);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RELEASE_BOUND, RELEASE_POLL, ReleaseHands, TaskbarRelease, release_wait_with};
    use crate::config::DockEdge;
    use crate::platform::{BandReading, ScreenRectangle, TaskbarWindowFacts};
    use std::time::Duration;

    /// A fake clock and taskbar: the strip is held for `held_looks` looks
    /// (always when `None`), and a rest wakes early after `wake_after` when
    /// set, as a sent message wakes it.
    struct FakeHands {
        clock: Duration,
        looks: u32,
        rests: u32,
        held_looks: Option<u32>,
        wake_after: Option<Duration>,
        longest_rest: Duration,
    }

    fn hands(held_looks: Option<u32>) -> FakeHands {
        FakeHands { clock: Duration::ZERO, looks: 0, rests: 0, held_looks, wake_after: None, longest_rest: Duration::ZERO }
    }

    impl ReleaseHands for FakeHands {
        fn elapsed(&self) -> Duration {
            self.clock
        }

        fn strip_held(&mut self) -> bool {
            self.looks += 1;
            self.held_looks.is_none_or(|held| self.looks <= held)
        }

        fn rest(&mut self, limit: Duration) {
            self.rests += 1;
            self.longest_rest = self.longest_rest.max(limit);
            self.clock += self.wake_after.map_or(limit, |wake| wake.min(limit));
        }
    }

    fn milliseconds(count: u64) -> Duration {
        Duration::from_millis(count)
    }

    #[test]
    fn nothing_held_ends_the_wait_at_once_with_no_rest() {
        let mut fake = hands(Some(0));
        assert_eq!(release_wait_with(&mut fake, RELEASE_BOUND, RELEASE_POLL), TaskbarRelease::NothingHeld);
        assert_eq!((fake.looks, fake.rests, fake.clock), (1, 0, Duration::ZERO));
    }

    #[test]
    fn the_wait_ends_on_the_look_that_finds_the_strip_released() {
        let mut fake = hands(Some(3));
        assert_eq!(release_wait_with(&mut fake, RELEASE_BOUND, RELEASE_POLL), TaskbarRelease::Released(milliseconds(150)));
        assert_eq!((fake.looks, fake.rests), (4, 3));
        assert_eq!(fake.longest_rest, RELEASE_POLL);
    }

    #[test]
    fn a_sent_message_wakes_the_wait_for_an_early_look() {
        let mut fake = hands(Some(2));
        fake.wake_after = Some(milliseconds(10));
        assert_eq!(release_wait_with(&mut fake, RELEASE_BOUND, RELEASE_POLL), TaskbarRelease::Released(milliseconds(20)));
    }

    #[test]
    fn a_strip_never_released_ends_the_wait_at_the_bound_exactly() {
        let mut fake = hands(None);
        assert_eq!(release_wait_with(&mut fake, RELEASE_BOUND, RELEASE_POLL), TaskbarRelease::StillHeld(RELEASE_BOUND));
        assert_eq!(fake.rests, 15, "750 ms in rests of 50 ms");
        let mut uneven = hands(None);
        let bound = milliseconds(120);
        assert_eq!(release_wait_with(&mut uneven, bound, RELEASE_POLL), TaskbarRelease::StillHeld(bound));
        assert_eq!(uneven.longest_rest, RELEASE_POLL, "the last rest stops at the bound");
        assert_eq!((RELEASE_BOUND, RELEASE_POLL), (milliseconds(750), milliseconds(50)));
    }

    /// A shown secondary taskbar, 48 px, with a bar of Hexway's stacked on it
    /// that never renegotiates during the wait, so the work area leaves 96 px
    /// out throughout; the taskbar never slides. The shell's query for the
    /// bar's flush band answers pushed until look `released_at` (never when
    /// `None`), flush from then on.
    struct StackedHands {
        clock: Duration,
        looks: u32,
        released_at: Option<u32>,
    }

    impl ReleaseHands for StackedHands {
        fn elapsed(&self) -> Duration {
            self.clock
        }

        fn strip_held(&mut self) -> bool {
            self.looks += 1;
            let rect = |left, top, right, bottom| ScreenRectangle { left, top, right, bottom };
            let screen = rect(1920, 0, 3840, 1080);
            let taskbar = TaskbarWindowFacts {
                window: 7,
                class: "Shell_SecondaryTrayWnd".to_owned(),
                process: 40,
                visible: true,
                rect: rect(1920, 1032, 3840, 1080),
                edge: DockEdge::Bottom,
                depth: 48,
                work_depth: 96,
            };
            let released = self.released_at.is_some_and(|at| self.looks >= at);
            let bottom = if released { 1080 } else { 1032 };
            let bar = BandReading {
                edge: DockEdge::Bottom,
                desired: rect(1920, 1032, 3840, 1080),
                queried: rect(1920, bottom - 48, 3840, bottom),
                granted: Some(rect(1920, 984, 3840, 1032)),
            };
            taskbar.holds_strip(screen, &[bar])
        }

        fn rest(&mut self, limit: Duration) {
            self.clock += limit;
        }
    }

    #[test]
    fn a_stacked_bar_ends_the_wait_on_the_first_look_after_the_release_without_waiting_for_the_slide() {
        let mut stacked = StackedHands { clock: Duration::ZERO, looks: 0, released_at: Some(3) };
        assert_eq!(release_wait_with(&mut stacked, RELEASE_BOUND, RELEASE_POLL), TaskbarRelease::Released(milliseconds(100)));
        assert_eq!(stacked.looks, 3);
        let mut at_once = StackedHands { clock: Duration::ZERO, looks: 0, released_at: Some(1) };
        assert_eq!(release_wait_with(&mut at_once, RELEASE_BOUND, RELEASE_POLL), TaskbarRelease::NothingHeld);
    }

    #[test]
    fn a_strip_explorer_never_lets_go_ends_the_wait_at_the_bound() {
        let mut never = StackedHands { clock: Duration::ZERO, looks: 0, released_at: None };
        assert_eq!(release_wait_with(&mut never, RELEASE_BOUND, RELEASE_POLL), TaskbarRelease::StillHeld(RELEASE_BOUND));
    }
}
