//! When Hexway's bars renegotiate their bands around a change to Explorer's
//! taskbar. Explorer releases its strip after it is told auto-hide and
//! hidden, not when it is told: the bars renegotiate at once, and again on
//! the layout passes that follow within a few seconds, so the band settles
//! where Explorer's strip no longer is. Every renegotiation is itself a
//! layout pass for the other appbars, so the passes that follow are answered
//! a bounded number of times, never in a loop. Pure: the clock comes in.

// -- Std Imports --
use std::time::Duration;

/// How long after a change to Explorer's taskbar a layout pass renegotiates.
const SETTLE_WINDOW: Duration = Duration::from_secs(3);
/// How many layout passes in that time renegotiate.
const PASSES_ANSWERED: u8 = 2;

/// What a change or a layout pass asks of the bars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum BandStep {
    /// Run every bar's full negotiation again.
    Renegotiate,
    Leave,
}

/// What a layout pass asks of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct LayoutAnswer {
    /// Have the tray look again: Explorer raises its tray window on a
    /// layout pass without showing its taskbar.
    pub(in crate::app) look_again: bool,
    pub(in crate::app) band: BandStep,
}

/// The bars' bands, settling after a change to Explorer's taskbar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct BandFollow {
    /// Until when layout passes renegotiate, and how many still may.
    settling: Option<(Duration, u8)>,
}

impl BandFollow {
    /// Explorer's taskbar changed at `now`: a take, a re-hide pass, a
    /// restart, a give-back. The bands renegotiate now.
    pub(in crate::app) fn taskbar_changed(&mut self, now: Duration) -> BandStep {
        self.settling = Some((now + SETTLE_WINDOW, PASSES_ANSWERED));
        BandStep::Renegotiate
    }

    /// The shell reported a layout pass at `now`, Hexway holding the
    /// taskbar's place or not.
    pub(in crate::app) fn answer_layout_pass(&mut self, now: Duration, holds: bool) -> LayoutAnswer {
        LayoutAnswer { look_again: holds, band: self.layout_pass(now) }
    }

    /// Whether a layout pass at `now` renegotiates the bands.
    fn layout_pass(&mut self, now: Duration) -> BandStep {
        match self.settling {
            Some((until, left)) if now < until && left > 0 => {
                self.settling = Some((until, left - 1));
                BandStep::Renegotiate
            }
            _ => {
                self.settling = None;
                BandStep::Leave
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BandFollow, BandStep, LayoutAnswer};
    use std::time::Duration;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn a_take_renegotiates_the_band_and_again_as_explorer_releases_its_strip() {
        let mut band = BandFollow::default();
        assert_eq!(band.layout_pass(SECOND), BandStep::Leave, "nothing changed: an app's pass is its own");
        assert_eq!(band.taskbar_changed(10 * SECOND), BandStep::Renegotiate, "the take");
        assert_eq!(band.layout_pass(10 * SECOND + SECOND / 2), BandStep::Renegotiate, "Explorer released its strip");
        assert_eq!(band.layout_pass(11 * SECOND), BandStep::Renegotiate);
        assert_eq!(band.layout_pass(11 * SECOND + SECOND / 2), BandStep::Leave, "never a loop of its own passes");
    }

    #[test]
    fn an_appbar_layout_pass_while_held_has_the_tray_look_again() {
        let mut band = BandFollow::default();
        let held = band.answer_layout_pass(SECOND, true);
        assert_eq!(held, LayoutAnswer { look_again: true, band: BandStep::Leave }, "another app's pass, long after the take");
        let beside = band.answer_layout_pass(2 * SECOND, false);
        assert!(!beside.look_again, "no role, nothing to raise");
    }

    #[test]
    fn a_pass_after_the_settling_time_is_left_alone() {
        let mut band = BandFollow::default();
        band.taskbar_changed(SECOND);
        assert_eq!(band.layout_pass(4 * SECOND), BandStep::Leave);
        assert_eq!(band.layout_pass(4 * SECOND + SECOND / 10), BandStep::Leave);
        assert_eq!(band.taskbar_changed(9 * SECOND), BandStep::Renegotiate, "each change settles again");
        assert_eq!(band.layout_pass(10 * SECOND), BandStep::Renegotiate);
    }
}
