//! The Bluetooth guard, on a clock the caller hands in: Bluetooth turned off
//! from Hexway asks to be kept off, and turns back on after 15 seconds
//! without an answer, so a person whose mouse and keyboard are Bluetooth
//! gets them back without touching anything. It arms only once the radio
//! itself reports off after Hexway asked for off, never on the click alone,
//! so a refused or slow toggle never arms a revert, and Bluetooth turned off
//! anywhere else is left alone. Keeping it off ends it, Bluetooth coming back
//! on by any route ends it, and so does the radio leaving the system. Nothing
//! else does: a radio gone unavailable for a moment (a driver reset, an
//! adapter waking) or airplane mode still gets its revert, which is harmless
//! when it is not needed. A revert Windows refuses, or that
//! never lands, is tried once more a few seconds later (the radio may not be
//! ready just after the machine wakes), then says so and stays until
//! Bluetooth is on, the person tries again, or dismisses it. From the ask on,
//! quitting or the session ending turns Bluetooth back on first, and the
//! network worker is kept for it. Every step the app takes is one this
//! module returns.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::ui::{RadioName, RadioStateShown};

/// How long Bluetooth waits to be kept off before it turns back on.
pub(in crate::app) const GUARD_TIME: Duration = Duration::from_secs(15);
/// How long after asking for off the radio's report still arms the guard.
const ASK_WINDOW: Duration = Duration::from_secs(10);
/// How long a revert waits for the radio to report on before it failed.
const REVERT_WAIT: Duration = Duration::from_secs(10);
/// How long after a failed revert its one retry goes.
const RETRY_AFTER: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Idle,
    /// Hexway asked Bluetooth off at this moment; the radio has not said.
    Asked { at: Duration },
    /// The radio is off and turns back on at this moment unless kept off.
    Armed { until: Duration },
    /// Hexway asked Bluetooth back on at `since`; `retry` says whether a
    /// failure tries once more.
    Reverting { since: Duration, retry: bool },
    /// The first revert failed; the retry goes at this moment.
    Retrying { at: Duration },
    /// Bluetooth could not be turned back on.
    Failed,
}

/// The guard's state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct BluetoothGuard {
    phase: Phase,
}

/// What the guard asks of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum GuardStep {
    None,
    /// The countdown runs: its line shows these seconds.
    Countdown(u32),
    /// Ask Windows to turn Bluetooth back on.
    TurnOn,
    /// The guard ended: its line goes.
    End,
    /// Bluetooth could not be turned back on: the line saying so shows, with
    /// a way to try again.
    Failed,
    /// The failure stands: its line shows again once nothing else does.
    StillFailed,
}

impl GuardStep {
    /// The radio change the step sends to the network worker, if any.
    pub(in crate::app) fn command(self) -> Option<(RadioName, bool)> {
        (self == GuardStep::TurnOn).then_some((RadioName::Bluetooth, true))
    }
}

impl BluetoothGuard {
    /// A tile asked `name` for `on` at `now`; `guarded` is the person's
    /// setting. Only Bluetooth asked off, guarded, starts the guard.
    pub(in crate::app) fn pressed(&mut self, name: RadioName, on: bool, guarded: bool, now: Duration) {
        let asks = name == RadioName::Bluetooth && !on && guarded;
        if asks && matches!(self.phase, Phase::Idle | Phase::Asked { .. }) {
            self.phase = Phase::Asked { at: now };
        }
    }

    /// Windows refused Bluetooth's change, or it could not be sent: an ask
    /// ends, a revert tries once more or fails, and a running countdown
    /// keeps running.
    pub(in crate::app) fn refused(&mut self, now: Duration) -> GuardStep {
        match self.phase {
            Phase::Asked { .. } => {
                self.phase = Phase::Idle;
                GuardStep::None
            }
            Phase::Reverting { retry: true, .. } => {
                self.phase = Phase::Retrying { at: now + RETRY_AFTER };
                GuardStep::None
            }
            Phase::Reverting { retry: false, .. } => {
                self.phase = Phase::Failed;
                GuardStep::Failed
            }
            _ => GuardStep::None,
        }
    }

    /// Bluetooth reported `state` at `now`, `None` when Windows lists it no
    /// more. On by any route ends the guard, and so does the radio leaving
    /// the system, with nothing left to turn on; unavailable keeps it.
    pub(in crate::app) fn reported(&mut self, state: Option<RadioStateShown>, now: Duration) -> GuardStep {
        match (self.phase, state) {
            (Phase::Idle, _) => GuardStep::None,
            (Phase::Asked { at }, _) if now.saturating_sub(at) > ASK_WINDOW => {
                self.phase = Phase::Idle;
                GuardStep::None
            }
            (Phase::Asked { .. }, Some(RadioStateShown::Off)) => {
                self.phase = Phase::Armed { until: now + GUARD_TIME };
                GuardStep::Countdown(self.seconds_left(now).unwrap_or_default())
            }
            (Phase::Asked { .. }, _) => GuardStep::None,
            (_, Some(RadioStateShown::On) | None) => {
                self.phase = Phase::Idle;
                GuardStep::End
            }
            _ => GuardStep::None,
        }
    }

    /// The clock moved to `now`: the countdown shows its seconds or ends in
    /// a revert, a revert that never landed fails, a retry goes, and a
    /// failure stands.
    pub(in crate::app) fn tick(&mut self, now: Duration) -> GuardStep {
        match self.phase {
            Phase::Armed { until } if now >= until => {
                self.phase = Phase::Reverting { since: now, retry: true };
                GuardStep::TurnOn
            }
            Phase::Armed { .. } => GuardStep::Countdown(self.seconds_left(now).unwrap_or_default()),
            Phase::Reverting { since, .. } if now.saturating_sub(since) >= REVERT_WAIT => self.refused(now),
            Phase::Retrying { at } if now >= at => {
                self.phase = Phase::Reverting { since: now, retry: false };
                GuardStep::TurnOn
            }
            Phase::Failed => GuardStep::StillFailed,
            _ => GuardStep::None,
        }
    }

    /// The person kept Bluetooth off. Returns whether a countdown was running.
    pub(in crate::app) fn keep_off(&mut self) -> bool {
        let armed = self.armed();
        if armed {
            self.phase = Phase::Idle;
        }
        armed
    }

    /// The person asked to try turning Bluetooth on again after a failure.
    pub(in crate::app) fn try_again(&mut self, now: Duration) -> GuardStep {
        if self.phase != Phase::Failed {
            return GuardStep::None;
        }
        self.phase = Phase::Reverting { since: now, retry: false };
        GuardStep::TurnOn
    }

    /// The person dismissed the failure's line: the guard lets go.
    pub(in crate::app) fn dismiss(&mut self) {
        if self.phase == Phase::Failed {
            self.phase = Phase::Idle;
        }
    }

    /// Hexway is quitting or the session ends: whether Bluetooth must be
    /// turned back on first, from the ask on. The guard ends either way.
    pub(in crate::app) fn before_quit(&mut self) -> bool {
        let holds = self.holds();
        self.phase = Phase::Idle;
        holds
    }

    /// The guard asked for something it may still have to put back: the
    /// network worker stays, and quitting turns Bluetooth back on.
    pub(in crate::app) fn holds(&self) -> bool {
        self.phase != Phase::Idle
    }

    /// The countdown runs, and "Keep off" is offered.
    pub(in crate::app) fn armed(&self) -> bool {
        matches!(self.phase, Phase::Armed { .. })
    }

    /// The whole seconds left of the countdown at `now`, rounded up.
    fn seconds_left(&self, now: Duration) -> Option<u32> {
        match self.phase {
            Phase::Armed { until } => Some(until.saturating_sub(now).as_secs_f32().ceil() as u32),
            _ => None,
        }
    }
}

/// Whether the network worker runs: for a bar showing quick settings, a
/// Start button whose logo shows status (when the person keeps it on), or a
/// guard that may still have to put Bluetooth back.
pub(in crate::app) fn network_worker_wanted(
    quick_settings: bool,
    (start_button, living_mark): (bool, bool),
    guard: &BluetoothGuard,
) -> bool {
    quick_settings || start_button && living_mark || guard.holds()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ASK_WINDOW, BluetoothGuard, GUARD_TIME, GuardStep, Phase, RETRY_AFTER, REVERT_WAIT, network_worker_wanted};
    use crate::ui::RadioName::{Bluetooth, WiFi};
    use crate::ui::RadioStateShown::{Off, On, Unavailable};
    use std::time::Duration;

    const SECOND: Duration = Duration::from_secs(1);

    /// A guard armed at `at`: asked off a second before, the radio off now.
    fn armed_at(at: Duration) -> BluetoothGuard {
        let mut guard = BluetoothGuard::default();
        guard.pressed(Bluetooth, false, true, at - SECOND);
        assert_eq!(guard.reported(Some(Off), at), GuardStep::Countdown(15));
        guard
    }

    /// A guard whose countdown ran out at `at`, its revert asked.
    fn reverting_at(at: Duration) -> BluetoothGuard {
        let mut guard = armed_at(at - GUARD_TIME);
        assert_eq!(guard.tick(at), GuardStep::TurnOn);
        guard
    }

    #[test]
    fn the_guard_arms_only_on_the_radios_own_off_after_hexway_asked_it_off() {
        let start = Duration::from_secs(100);
        let mut guard = BluetoothGuard::default();
        guard.pressed(Bluetooth, false, true, start);
        assert!(!guard.armed() && guard.holds(), "the click alone arms nothing, but the guard holds");
        assert_eq!(guard.reported(Some(On), start + SECOND), GuardStep::None, "still on: still asking");
        assert_eq!(guard.reported(Some(Off), start + 2 * SECOND), GuardStep::Countdown(15));
        assert!(guard.armed());
        for (name, on, guarded) in [(WiFi, false, true), (Bluetooth, true, true), (Bluetooth, false, false)] {
            let mut other = BluetoothGuard::default();
            other.pressed(name, on, guarded, start);
            assert!(!other.holds(), "{name:?} {on} {guarded}");
            assert_eq!(other.reported(Some(Off), start + SECOND), GuardStep::None);
        }
    }

    #[test]
    fn bluetooth_turned_off_elsewhere_refused_or_late_never_arms() {
        let mut guard = BluetoothGuard::default();
        assert_eq!(guard.reported(Some(Off), SECOND), GuardStep::None, "off from the Windows toggle");
        guard.pressed(Bluetooth, false, true, 2 * SECOND);
        assert_eq!(guard.refused(2 * SECOND), GuardStep::None);
        assert!(!guard.holds());
        assert_eq!(guard.reported(Some(Off), 3 * SECOND), GuardStep::None, "refused, then off by another route");
        guard.pressed(Bluetooth, false, true, 10 * SECOND);
        let late = 10 * SECOND + ASK_WINDOW + SECOND;
        assert_eq!(guard.reported(Some(Off), late), GuardStep::None, "an off long after the ask is not ours");
        assert!(!guard.holds());
        let mut on_time = BluetoothGuard::default();
        on_time.pressed(Bluetooth, false, true, SECOND);
        assert_eq!(on_time.reported(Some(Off), SECOND + ASK_WINDOW), GuardStep::Countdown(15), "the last moment counts");
    }

    #[test]
    fn a_refused_tap_during_the_countdown_keeps_the_revert() {
        let start = Duration::from_secs(30);
        let mut guard = armed_at(start);
        assert_eq!(guard.refused(start + SECOND), GuardStep::None);
        assert!(guard.armed());
        assert_eq!(guard.tick(start + GUARD_TIME), GuardStep::TurnOn);
    }

    #[test]
    fn the_countdown_counts_down_then_asks_bluetooth_back_on_once() {
        let start = Duration::from_secs(20);
        let mut guard = armed_at(start);
        assert_eq!(guard.tick(start + Duration::from_millis(500)), GuardStep::Countdown(15));
        assert_eq!(guard.tick(start + Duration::from_millis(1_500)), GuardStep::Countdown(14));
        assert_eq!(guard.tick(start + GUARD_TIME - Duration::from_millis(1)), GuardStep::Countdown(1));
        let due = guard.tick(start + GUARD_TIME);
        assert_eq!(due, GuardStep::TurnOn);
        assert_eq!(due.command(), Some((Bluetooth, true)), "the revert turns Bluetooth on");
        assert!(!guard.armed() && guard.holds());
        assert_eq!(guard.tick(start + GUARD_TIME + SECOND), GuardStep::None, "once");
        assert_eq!(guard.reported(Some(On), start + GUARD_TIME + SECOND), GuardStep::End);
        assert!(!guard.holds());
        assert_eq!(GuardStep::Countdown(3).command(), None);
    }

    #[test]
    fn keep_off_cancels_and_nothing_reverts_after() {
        let start = Duration::from_secs(50);
        let mut guard = armed_at(start);
        assert!(guard.keep_off());
        assert!(!guard.holds());
        assert_eq!(guard.tick(start + GUARD_TIME * 2), GuardStep::None, "kept off stays off");
        assert!(!guard.keep_off(), "nothing left to keep");
        assert!(!guard.before_quit(), "quit leaves a kept radio off");
    }

    #[test]
    fn a_failed_revert_tries_once_more_then_says_so_until_it_is_on() {
        let start = Duration::from_secs(40);
        let mut guard = reverting_at(start);
        assert_eq!(guard.refused(start + SECOND), GuardStep::None, "the first failure waits for its retry");
        assert_eq!(guard.tick(start + SECOND + RETRY_AFTER - Duration::from_millis(1)), GuardStep::None);
        let retry = start + SECOND + RETRY_AFTER;
        assert_eq!(guard.tick(retry), GuardStep::TurnOn);
        assert_eq!(guard.refused(retry + SECOND), GuardStep::Failed);
        assert_eq!(guard.tick(retry + 2 * SECOND), GuardStep::StillFailed, "the failure keeps saying so");
        assert!(guard.holds() && guard.before_quit(), "quitting still tries");
        let mut failed = BluetoothGuard { phase: Phase::Failed };
        assert_eq!(failed.try_again(start), GuardStep::TurnOn);
        assert_eq!(failed.try_again(start), GuardStep::None, "one ask at a time");
        assert_eq!(failed.refused(start + SECOND), GuardStep::Failed, "a second try has no retry of its own");
        assert_eq!(failed.reported(Some(On), start + 2 * SECOND), GuardStep::End);
        assert!(!failed.holds());
        let mut dismissed = BluetoothGuard { phase: Phase::Failed };
        dismissed.dismiss();
        assert!(!dismissed.holds());
        let mut armed = armed_at(start);
        armed.dismiss();
        assert!(armed.armed(), "dismissing is for a failure only");
    }

    #[test]
    fn a_revert_that_never_lands_counts_as_failed() {
        let start = Duration::from_secs(60);
        let mut guard = reverting_at(start);
        assert_eq!(guard.tick(start + REVERT_WAIT - SECOND), GuardStep::None);
        assert_eq!(guard.tick(start + REVERT_WAIT), GuardStep::None, "the retry is set");
        let retry = start + REVERT_WAIT + RETRY_AFTER;
        assert_eq!(guard.tick(retry), GuardStep::TurnOn);
        assert_eq!(guard.tick(retry + REVERT_WAIT), GuardStep::Failed);
    }

    #[test]
    fn quitting_turns_bluetooth_back_on_from_the_ask_on() {
        let mut asked = BluetoothGuard::default();
        asked.pressed(Bluetooth, false, true, SECOND);
        assert!(asked.before_quit(), "Hexway asked for off: it puts it back");
        assert!(!asked.holds());
        assert!(armed_at(Duration::from_secs(5)).before_quit());
        assert!(reverting_at(Duration::from_secs(30)).before_quit());
        assert!(!BluetoothGuard::default().before_quit());
    }

    #[test]
    fn bluetooth_back_on_or_gone_from_the_system_ends_the_guard_without_a_revert() {
        for state in [Some(On), None] {
            let start = Duration::from_secs(9);
            let mut guard = armed_at(start);
            assert_eq!(guard.reported(state, start + SECOND), GuardStep::End, "{state:?}");
            assert_eq!(guard.tick(start + GUARD_TIME * 2), GuardStep::None, "{state:?}");
        }
        let start = Duration::from_secs(9);
        let mut blinked = armed_at(start);
        assert_eq!(blinked.reported(Some(Unavailable), start + SECOND), GuardStep::None, "unavailable for a moment");
        assert_eq!(blinked.tick(start + GUARD_TIME), GuardStep::TurnOn, "the revert still goes");
        let mut guard = armed_at(Duration::from_secs(9));
        assert_eq!(guard.reported(Some(Off), Duration::from_secs(10)), GuardStep::None, "still off: still counting");
        guard.pressed(Bluetooth, false, true, Duration::from_secs(11));
        assert!(guard.armed(), "asking again keeps the countdown");
    }

    #[test]
    fn the_network_worker_stays_while_the_guard_holds() {
        let mut guard = BluetoothGuard::default();
        assert!(!network_worker_wanted(false, (false, true), &guard));
        assert!(network_worker_wanted(true, (false, false), &guard) && network_worker_wanted(false, (true, true), &guard));
        assert!(!network_worker_wanted(false, (true, false), &guard), "a logo kept from showing status needs no network");
        guard.pressed(Bluetooth, false, true, SECOND);
        assert!(network_worker_wanted(false, (false, false), &guard), "asked: kept");
        guard.reported(Some(Off), 2 * SECOND);
        assert!(network_worker_wanted(false, (false, false), &guard), "armed: kept");
    }
}
