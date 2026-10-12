//! The volume by the wheel and the middle button over the bar's status
//! elements. A notch moves the level 2. One gesture (notches with no pause of
//! 500 ms between them) raises the level by 20 at most, so a free-spinning
//! wheel cannot put headphones at 100; lowering is never held back. Turning
//! up while muted unmutes; turning down while muted lowers the level and
//! stays muted, so less never means suddenly louder. A gesture builds on its
//! own target, taken from the reading at its start, so a reading that lags
//! behind the notches never loses one; every result is an absolute level.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::ui::VolumeShown;

/// How far one notch moves the level.
pub(in crate::app) const NOTCH_STEP: u8 = 2;
/// The most one gesture raises the level.
pub(in crate::app) const GESTURE_RAISE: u8 = 20;
/// The pause that ends a gesture.
pub(in crate::app) const GESTURE_PAUSE: Duration = Duration::from_millis(500);

/// A gesture under way: when its last notch came, on the caller's clock, how
/// far it has raised the level, and the level it has reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct WheelGesture {
    last: Duration,
    raised: u8,
    target: u8,
    muted: bool,
}

/// What a turn of the wheel asks of the output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct WheelOutcome {
    /// The level to set, absolute.
    pub(in crate::app) level: u8,
    /// Unmute too.
    pub(in crate::app) unmute: bool,
    /// The gesture is held at its raise and the wheel asked for more.
    pub(in crate::app) capped: bool,
}

/// Fold `notches` (positive away from the person) at `now` into `gesture`,
/// against what the volume shows. `None` when there is no level to move.
pub(in crate::app) fn on_notches(
    gesture: &mut Option<WheelGesture>,
    now: Duration,
    notches: i32,
    shown: VolumeShown,
) -> Option<WheelOutcome> {
    let VolumeShown::Level { level, muted } = shown else {
        return None;
    };
    let current = gesture
        .filter(|gesture| now.saturating_sub(gesture.last) < GESTURE_PAUSE)
        .unwrap_or(WheelGesture {
            last: now,
            raised: 0,
            target: level.min(100),
            muted,
        });
    let steps = notches.unsigned_abs().min(100) as u8;
    let wanted = steps.saturating_mul(NOTCH_STEP);
    let (target, raised, capped, unmute) = if notches > 0 {
        let allowed = GESTURE_RAISE.saturating_sub(current.raised);
        let target = current.target.saturating_add(wanted.min(allowed)).min(100);
        let raised = current.raised + (target - current.target);
        (target, raised, wanted > allowed && target < 100, current.muted)
    } else {
        (current.target.saturating_sub(wanted), current.raised, false, false)
    };
    *gesture = Some(WheelGesture {
        last: now,
        raised,
        target,
        muted: current.muted && !unmute,
    });
    Some(WheelOutcome {
        level: target,
        unmute,
        capped,
    })
}

/// Whether the gesture is still under way at `now`.
pub(in crate::app) fn gesture_live(gesture: Option<WheelGesture>, now: Duration) -> bool {
    gesture.is_some_and(|gesture| now.saturating_sub(gesture.last) < GESTURE_PAUSE)
}

/// What a middle click asks: the mute the other way, or nothing when there
/// is no output.
pub(in crate::app) fn middle_click_mute(shown: VolumeShown) -> Option<bool> {
    match shown {
        VolumeShown::Level { muted, .. } => Some(!muted),
        VolumeShown::Unknown | VolumeShown::NoOutput => None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GESTURE_PAUSE, WheelOutcome, gesture_live, middle_click_mute, on_notches};
    use crate::ui::VolumeShown;
    use std::time::Duration;

    fn level(level: u8, muted: bool) -> VolumeShown {
        VolumeShown::Level { level, muted }
    }

    fn at(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn a_notch_moves_two_and_one_fast_flick_raises_twenty_at_most() {
        let mut gesture = None;
        let first = on_notches(&mut gesture, at(0), 1, level(40, false));
        assert_eq!(first, Some(WheelOutcome { level: 42, unmute: false, capped: false }));
        let flick = on_notches(&mut gesture, at(100), 30, level(42, false));
        assert_eq!(flick, Some(WheelOutcome { level: 60, unmute: false, capped: true }));
        let more = on_notches(&mut gesture, at(200), 1, level(60, false));
        assert_eq!(more.map(|outcome| (outcome.level, outcome.capped)), Some((60, true)));
        assert!(gesture_live(gesture, at(200 + 499)));
        assert!(!gesture_live(gesture, at(200) + GESTURE_PAUSE));
        let after_pause = on_notches(&mut gesture, at(200) + GESTURE_PAUSE, 1, level(60, false));
        assert_eq!(after_pause.map(|outcome| outcome.level), Some(62), "a pause starts a new gesture");
    }

    #[test]
    fn a_thirty_notch_spin_in_the_panel_is_held_by_the_ear_guard() {
        // The panel hands on its notches; the feed lags at the first level.
        let mut gesture = None;
        let spin = on_notches(&mut gesture, at(0), 30, level(40, false));
        assert_eq!(spin, Some(WheelOutcome { level: 60, unmute: false, capped: true }));
        let lagging = on_notches(&mut gesture, at(50), 30, level(40, false));
        assert_eq!(lagging.map(|outcome| outcome.level), Some(60), "never 100");
    }

    #[test]
    fn lowering_is_never_held_and_the_level_stays_in_range() {
        let mut gesture = None;
        let down = on_notches(&mut gesture, at(0), -40, level(90, false));
        assert_eq!(down.map(|outcome| outcome.level), Some(10));
        assert_eq!(on_notches(&mut gesture, at(10), -40, level(10, false)).map(|outcome| outcome.level), Some(0));
        let mut gesture = None;
        let top = on_notches(&mut gesture, at(0), 30, level(95, false));
        assert_eq!(top, Some(WheelOutcome { level: 100, unmute: false, capped: false }), "full is not held");
    }

    #[test]
    fn a_gesture_builds_on_its_own_target_when_the_reading_lags() {
        let mut gesture = None;
        on_notches(&mut gesture, at(0), 1, level(40, false));
        let second = on_notches(&mut gesture, at(50), 1, level(40, false));
        assert_eq!(second.map(|outcome| outcome.level), Some(44), "the stale 40 is not used again");
        let down_then_up = on_notches(&mut gesture, at(100), -2, level(40, false));
        assert_eq!(down_then_up.map(|outcome| outcome.level), Some(40));
        let up = on_notches(&mut gesture, at(150), 20, level(40, false));
        assert_eq!(up.map(|outcome| outcome.level), Some(56), "only the raise counts against the cap");
    }

    #[test]
    fn up_unmutes_and_down_stays_muted() {
        let mut gesture = None;
        let down = on_notches(&mut gesture, at(0), -1, level(50, true));
        assert_eq!(down, Some(WheelOutcome { level: 48, unmute: false, capped: false }));
        let up = on_notches(&mut gesture, at(100), 1, level(48, true));
        assert_eq!(up, Some(WheelOutcome { level: 50, unmute: true, capped: false }));
        let again = on_notches(&mut gesture, at(200), 1, level(50, true));
        assert_eq!(again.map(|outcome| outcome.unmute), Some(false), "unmuted once per gesture");
        let mut gesture = None;
        assert_eq!(on_notches(&mut gesture, at(0), 1, VolumeShown::NoOutput), None);
        assert_eq!(gesture, None);
    }

    #[test]
    fn a_middle_click_turns_the_mute_round_and_needs_an_output() {
        assert_eq!(middle_click_mute(level(30, false)), Some(true));
        assert_eq!(middle_click_mute(level(30, true)), Some(false));
        assert_eq!(middle_click_mute(VolumeShown::NoOutput), None);
        assert_eq!(middle_click_mute(VolumeShown::Unknown), None);
    }
}
