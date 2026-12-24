//! Making sure the bars' bands settled after a change to Explorer's
//! taskbar: a take, a re-hide, an Explorer restart, a give-back. Explorer
//! does not always follow such a change with the layout passes the bars
//! answer, and a band negotiated while its strip was still reserved keeps a
//! dead strip beside the bar. So the bands are looked at on a short schedule
//! after the change, renegotiated while one does not sit where it should,
//! and left alone as soon as all do; after the last look Hexway gives up and
//! says so once. Pure: the clock and the rects come in.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::config::DockEdge;
use crate::platform::ScreenRectangle;

/// When the bands are looked at, after the change.
pub(in crate::app) const BAND_LOOKS: [Duration; 4] =
    [Duration::from_millis(500), Duration::from_millis(1500), Duration::from_secs(3), Duration::from_secs(6)];

/// What a look at the bands asks of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum BandLook {
    /// Every band sits where it should: the check ends.
    Settled,
    /// Renegotiate the bands now, and look again after `next`.
    Renegotiate { next: Duration },
    /// The last look still found a band out of place: the check ends.
    GiveUp,
}

/// The looks after the last change to Explorer's taskbar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct BandCheck {
    /// When the change came, while the looks run, and how many were made.
    since: Option<Duration>,
    looked: usize,
}

impl BandCheck {
    /// Explorer's taskbar changed at `now`: the looks start over, the first
    /// due after the wait returned.
    pub(in crate::app) fn start(&mut self, now: Duration) -> Duration {
        *self = BandCheck { since: Some(now), looked: 0 };
        BAND_LOOKS[0]
    }

    /// Which look is due, counting from 0, while a check runs.
    pub(in crate::app) fn due_look(&self) -> Option<usize> {
        self.since.map(|_| self.looked)
    }

    /// The bands were looked at, at `now`, and every one `matched` or not;
    /// `None` when no check runs.
    pub(in crate::app) fn looked(&mut self, now: Duration, matched: bool) -> Option<BandLook> {
        let since = self.since?;
        if matched {
            *self = BandCheck::default();
            return Some(BandLook::Settled);
        }
        self.looked += 1;
        match BAND_LOOKS.get(self.looked) {
            Some(at) => Some(BandLook::Renegotiate { next: (since + *at).saturating_sub(now) }),
            None => {
                *self = BandCheck::default();
                Some(BandLook::GiveUp)
            }
        }
    }
}

/// Whether a docked bar at `edge`, its window filling `bar` on a screen
/// filling `monitor`, sits where it should, `stack` being the windows of
/// every docked bar on that edge of that screen: the work area starts at the
/// inner edge of the innermost one, the bar sits against the bar outside it,
/// and the outermost, while Hexway holds the taskbar (`held`), is flush with
/// the screen's edge, since no strip of Explorer's is left there. Another
/// app's appbar between two bars reads as a strip out of place.
pub(in crate::app) fn band_matches(
    edge: DockEdge,
    (bar, stack): (ScreenRectangle, &[ScreenRectangle]),
    (monitor, work_area): (ScreenRectangle, ScreenRectangle),
    held: bool,
) -> bool {
    let (outer, inner) = depths(edge, bar, monitor);
    let mut innermost = inner;
    let mut outermost = outer;
    let mut against = false;
    for other in stack {
        let (other_outer, other_inner) = depths(edge, *other, monitor);
        innermost = innermost.max(other_inner);
        outermost = outermost.min(other_outer);
        against |= *other != bar && other_inner == outer;
    }
    let seated = if outer == outermost { outer == 0 || !held } else { against };
    work_depth(edge, monitor, work_area) == innermost && seated
}

/// How far in from the screen's edge at `edge` the window `bar` starts and
/// ends, in pixels.
pub(super) fn depths(edge: DockEdge, bar: ScreenRectangle, monitor: ScreenRectangle) -> (i32, i32) {
    match edge {
        DockEdge::Bottom => (monitor.bottom - bar.bottom, monitor.bottom - bar.top),
        DockEdge::Top => (bar.top - monitor.top, bar.bottom - monitor.top),
        DockEdge::Left => (bar.left - monitor.left, bar.right - monitor.left),
        DockEdge::Right => (monitor.right - bar.right, monitor.right - bar.left),
    }
}

/// How far in from the screen's edge at `edge` the work area starts.
pub(super) fn work_depth(edge: DockEdge, monitor: ScreenRectangle, work_area: ScreenRectangle) -> i32 {
    match edge {
        DockEdge::Bottom => monitor.bottom - work_area.bottom,
        DockEdge::Top => work_area.top - monitor.top,
        DockEdge::Left => work_area.left - monitor.left,
        DockEdge::Right => monitor.right - work_area.right,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BAND_LOOKS, BandCheck, BandLook, band_matches};
    use crate::config::DockEdge;
    use crate::platform::{ScreenRectangle, window_over};
    use std::time::Duration;

    fn at(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle { left, top, right, bottom }
    }

    #[test]
    fn the_looks_come_at_half_a_second_then_one_and_a_half_three_and_six() {
        let mut check = BandCheck::default();
        assert_eq!(check.looked(at(0), false), None, "no check runs");
        assert_eq!(check.due_look(), None);
        assert_eq!(check.start(at(10_000)), at(500));
        assert_eq!(check.due_look(), Some(0));
        assert_eq!(check.looked(at(10_500), false), Some(BandLook::Renegotiate { next: at(1000) }));
        assert_eq!(check.due_look(), Some(1), "the look at 1.5 s");
        assert_eq!(check.looked(at(11_500), false), Some(BandLook::Renegotiate { next: at(1500) }));
        assert_eq!(check.looked(at(13_000), false), Some(BandLook::Renegotiate { next: at(3000) }));
        assert_eq!(check.looked(at(16_000), false), Some(BandLook::GiveUp), "after the last look");
        assert_eq!(check.looked(at(17_000), false), None, "and nothing after it");
        assert_eq!(BAND_LOOKS.len(), 4);
    }

    #[test]
    fn the_looks_stop_as_soon_as_every_band_matches_and_a_new_change_starts_them_over() {
        let mut check = BandCheck::default();
        check.start(at(0));
        assert_eq!(check.looked(at(500), false), Some(BandLook::Renegotiate { next: at(1000) }));
        assert_eq!(check.looked(at(1500), true), Some(BandLook::Settled));
        assert_eq!(check.looked(at(3000), false), None, "settled: nothing more");
        check.start(at(5000));
        check.looked(at(5500), false);
        assert_eq!(check.start(at(6000)), at(500), "a new change starts the looks over");
        assert_eq!(check.looked(at(6500), false), Some(BandLook::Renegotiate { next: at(1000) }));
        assert_eq!(check.looked(at(8500), false), Some(BandLook::Renegotiate { next: at(500) }), "a late look waits less");
    }

    /// Whether a bar alone on its edge matches.
    fn alone(edge: DockEdge, bar: ScreenRectangle, (screen, work_area): (ScreenRectangle, ScreenRectangle), held: bool) -> bool {
        band_matches(edge, (bar, &[bar]), (screen, work_area), held)
    }

    #[test]
    fn a_dead_strip_between_a_bar_and_the_work_area_never_matches() {
        let screen = rect(0, 0, 1280, 823);
        let bar = rect(0, 775, 1280, 823);
        assert!(alone(DockEdge::Bottom, bar, (screen, rect(0, 0, 1280, 775)), true));
        assert!(!alone(DockEdge::Bottom, bar, (screen, rect(0, 0, 1280, 727)), true), "48 px short");
        let stacked = rect(0, 727, 1280, 775);
        assert!(!alone(DockEdge::Bottom, stacked, (screen, rect(0, 0, 1280, 727)), true), "over Explorer's strip while held");
        assert!(alone(DockEdge::Bottom, stacked, (screen, rect(0, 0, 1280, 727)), false), "beside a shown taskbar");
    }

    #[test]
    fn each_edge_is_checked_on_its_own_side() {
        let screen = rect(0, 0, 1920, 1080);
        assert!(alone(DockEdge::Top, rect(0, 0, 1920, 48), (screen, rect(0, 48, 1920, 1080)), true));
        assert!(!alone(DockEdge::Top, rect(0, 0, 1920, 48), (screen, rect(0, 96, 1920, 1080)), true));
        assert!(alone(DockEdge::Left, rect(0, 0, 56, 1080), (screen, rect(56, 0, 1920, 1080)), true));
        assert!(!alone(DockEdge::Left, rect(48, 0, 104, 1080), (screen, rect(104, 0, 1920, 1080)), true));
        assert!(alone(DockEdge::Right, rect(1864, 0, 1920, 1080), (screen, rect(0, 0, 1864, 1080)), true));
        assert!(!alone(DockEdge::Right, rect(1864, 0, 1920, 1080), (screen, rect(0, 0, 1816, 1080)), true));
    }

    #[test]
    fn two_bottom_bars_match_when_stacked_against_each_other_and_the_work_area() {
        let screen = rect(0, 0, 1280, 823);
        let (outer, inner) = (rect(0, 775, 1280, 823), rect(0, 727, 1280, 775));
        let stack = [outer, inner];
        let both = |work_area, held| {
            [outer, inner].iter().all(|bar| band_matches(DockEdge::Bottom, (*bar, &stack), (screen, work_area), held))
        };
        assert!(both(rect(0, 0, 1280, 727), true), "the work area starts at the inner bar");
        assert!(!both(rect(0, 0, 1280, 679), true), "a dead strip inside the inner bar");
        assert!(!both(rect(0, 0, 1280, 775), true), "the work area over the inner bar");
        let apart = [outer, rect(0, 679, 1280, 727)];
        let gap = |bar| band_matches(DockEdge::Bottom, (bar, &apart), (screen, rect(0, 0, 1280, 679)), true);
        assert!(gap(outer), "the outer bar is flush and the work area starts at the innermost");
        assert!(!gap(apart[1]), "a strip between the two, another appbar's or a dead one");
        let raised = [rect(0, 727, 1280, 775), rect(0, 679, 1280, 727)];
        let over = |bar, held| band_matches(DockEdge::Bottom, (bar, &raised), (screen, rect(0, 0, 1280, 679)), held);
        assert!(!over(raised[0], true), "the outermost over Explorer's strip while held");
        assert!(over(raised[0], false) && over(raised[1], false), "both beside a shown taskbar");
    }

    #[test]
    fn a_bar_whose_window_reaches_past_its_band_matches_by_the_band_on_every_edge() {
        let screen = rect(1920, -200, 3840, 880);
        let cases = [
            (DockEdge::Bottom, ScreenRectangle { top: 792, ..screen }, ScreenRectangle { bottom: 792, ..screen }),
            (DockEdge::Top, ScreenRectangle { bottom: -112, ..screen }, ScreenRectangle { top: -112, ..screen }),
            (DockEdge::Left, ScreenRectangle { right: 2008, ..screen }, ScreenRectangle { left: 2008, ..screen }),
            (DockEdge::Right, ScreenRectangle { left: 3752, ..screen }, ScreenRectangle { right: 3752, ..screen }),
        ];
        for (edge, band, work_area) in cases {
            let window = window_over(edge, band, 40);
            assert!(alone(edge, window_over(edge, window, -40), (screen, work_area), true), "{edge:?}");
            assert!(!alone(edge, window, (screen, work_area), true), "{edge:?}: by its window it never matches");
        }
    }
}
