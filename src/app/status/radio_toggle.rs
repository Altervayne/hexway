//! A radio tile's moments between a click and Windows' answer, on a clock
//! the caller hands in: the tile says "Turning on..." or "Turning off..."
//! until the radio reports the new state, and further clicks on it do
//! nothing until then, 3 seconds at most, so an impatient double click never
//! toggles twice. A change Windows refused says so for 3 seconds, then the
//! real state shows. A radio that is unavailable takes no click.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::ui::{RadioName, RadioStateShown, RadioStrip};

/// How long a tile waits for its radio before it shows the real state again.
pub(in crate::app) const PENDING_LIMIT: Duration = Duration::from_secs(3);
/// How long a refusal shows.
pub(in crate::app) const REFUSAL_SHOWN: Duration = Duration::from_secs(3);

/// A change under way: the state asked for and when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pending {
    on: bool,
    since: Duration,
}

/// Every radio's change under way, and the last refusal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct RadioToggles {
    pending: [Option<Pending>; 2],
    refused: Option<Duration>,
}

impl RadioToggles {
    /// A click on `radio`'s tile at `now`, the radio showing `state`: the
    /// state to ask Windows for, or `None` when the click does nothing.
    pub(in crate::app) fn press(&mut self, radio: RadioName, state: RadioStateShown, now: Duration) -> Option<bool> {
        if self.pending(radio, now).is_some() {
            return None;
        }
        let on = match state {
            RadioStateShown::On => false,
            RadioStateShown::Off => true,
            RadioStateShown::Unavailable => return None,
        };
        self.pending[radio.index()] = Some(Pending { on, since: now });
        Some(on)
    }

    /// The radio reported `state`: a change waiting for it is done.
    pub(in crate::app) fn reported(&mut self, radio: RadioName, state: Option<RadioStateShown>) {
        let slot = &mut self.pending[radio.index()];
        let arrived = match (*slot, state) {
            (Some(pending), Some(RadioStateShown::On)) => pending.on,
            (Some(pending), Some(RadioStateShown::Off)) => !pending.on,
            (Some(_), Some(RadioStateShown::Unavailable) | None) => true,
            (None, _) => false,
        };
        if arrived {
            *slot = None;
        }
    }

    /// Windows refused `radio`'s change at `now`.
    pub(in crate::app) fn refused(&mut self, radio: RadioName, now: Duration) {
        self.pending[radio.index()] = None;
        self.refused = Some(now);
    }

    /// The change `radio`'s tile waits for at `now`: `Some(true)` turning on.
    pub(in crate::app) fn pending(&self, radio: RadioName, now: Duration) -> Option<bool> {
        self.pending[radio.index()]
            .filter(|pending| now.saturating_sub(pending.since) < PENDING_LIMIT)
            .map(|pending| pending.on)
    }

    /// Whether a refusal shows at `now`.
    pub(in crate::app) fn refusal_shown(&self, now: Duration) -> bool {
        self.refused.is_some_and(|at| now.saturating_sub(at) < REFUSAL_SHOWN)
    }

    /// What the strip under the tiles says at `now`, the guard's question
    /// first.
    pub(in crate::app) fn strip(&self, guard_armed: bool, now: Duration) -> RadioStrip {
        if guard_armed {
            RadioStrip::KeepOff
        } else if self.refusal_shown(now) {
            RadioStrip::Refused
        } else {
            RadioStrip::None
        }
    }

    /// When the tiles next change on their own after `now`: a wait running
    /// out, or a refusal's time ending.
    pub(in crate::app) fn deadline(&self, now: Duration) -> Option<Duration> {
        let waits = self.pending.iter().flatten().map(|pending| pending.since + PENDING_LIMIT);
        let refusal = self.refused.map(|at| at + REFUSAL_SHOWN);
        waits.chain(refusal).filter(|at| *at > now).min()
    }
}

/// The radios the worker counted a refusal for since `seen`, its count when
/// last looked at.
pub(in crate::app) fn refused_since(seen: [u32; 2], counted: [u32; 2]) -> impl Iterator<Item = RadioName> {
    RadioName::ALL.into_iter().filter(move |name| counted[name.index()] > seen[name.index()])
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PENDING_LIMIT, REFUSAL_SHOWN, RadioToggles, refused_since};
    use crate::ui::RadioName::{Bluetooth, WiFi};
    use crate::ui::RadioStateShown::{Off, On, Unavailable};
    use crate::ui::RadioStrip;
    use std::time::Duration;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn a_click_asks_for_the_other_state_and_a_second_click_waits_for_the_first() {
        let mut toggles = RadioToggles::default();
        assert_eq!(toggles.press(WiFi, On, SECOND), Some(false));
        assert_eq!(toggles.pending(WiFi, SECOND), Some(false));
        assert_eq!(toggles.press(WiFi, On, 2 * SECOND), None, "a double click toggles once");
        assert_eq!(toggles.press(Bluetooth, Off, 2 * SECOND), Some(true), "each tile waits on its own");
        toggles.reported(WiFi, Some(On));
        assert_eq!(toggles.pending(WiFi, 2 * SECOND), Some(false), "still on: still waiting");
        toggles.reported(WiFi, Some(Off));
        assert_eq!(toggles.pending(WiFi, 2 * SECOND), None);
        assert_eq!(toggles.press(WiFi, Off, 3 * SECOND), Some(true));
        assert_eq!(toggles.press(Bluetooth, Unavailable, SECOND * 9), None, "unavailable takes no click");
    }

    #[test]
    fn the_wait_ends_after_three_seconds_and_the_tile_takes_clicks_again() {
        let mut toggles = RadioToggles::default();
        toggles.press(Bluetooth, On, SECOND);
        assert_eq!(toggles.deadline(SECOND), Some(SECOND + PENDING_LIMIT));
        assert_eq!(toggles.pending(Bluetooth, SECOND + PENDING_LIMIT - Duration::from_millis(1)), Some(false));
        assert_eq!(toggles.pending(Bluetooth, SECOND + PENDING_LIMIT), None);
        assert_eq!(toggles.press(Bluetooth, On, SECOND + PENDING_LIMIT), Some(false));
        let mut gone = RadioToggles::default();
        gone.press(WiFi, Off, SECOND);
        gone.reported(WiFi, None);
        assert_eq!(gone.pending(WiFi, SECOND), None, "a radio that went away waits for nothing");
    }

    #[test]
    fn a_refusal_shows_three_seconds_and_the_guard_question_comes_first() {
        let mut toggles = RadioToggles::default();
        toggles.press(WiFi, Off, SECOND);
        toggles.refused(WiFi, 2 * SECOND);
        assert_eq!(toggles.pending(WiFi, 2 * SECOND), None, "refused: the real state shows");
        assert_eq!(toggles.strip(false, 2 * SECOND), RadioStrip::Refused);
        assert_eq!(toggles.strip(true, 2 * SECOND), RadioStrip::KeepOff);
        assert_eq!(toggles.deadline(2 * SECOND), Some(2 * SECOND + REFUSAL_SHOWN));
        assert_eq!(toggles.strip(false, 2 * SECOND + REFUSAL_SHOWN), RadioStrip::None);
        assert_eq!(toggles.deadline(2 * SECOND + REFUSAL_SHOWN), None);
        assert_eq!(RadioToggles::default().strip(false, SECOND), RadioStrip::None);
    }

    #[test]
    fn each_new_refusal_the_worker_counts_is_seen_once() {
        let seen = |before, after| refused_since(before, after).collect::<Vec<_>>();
        assert_eq!(seen([0, 0], [0, 1]), [Bluetooth]);
        assert_eq!(seen([2, 1], [3, 1]), [WiFi]);
        assert_eq!(seen([1, 1], [1, 1]), []);
        assert_eq!(seen([0, 0], [1, 1]), [WiFi, Bluetooth]);
    }
}
