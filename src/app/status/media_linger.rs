//! Which session the bar's media controls show. They follow Windows' current
//! session, the one the media keys control, unless the person hid its player.
//! A session comes onto the bar when it plays; paused, it stays as long as
//! the linger setting says (ten minutes by default, until it closes, or not
//! at all), then leaves the bar while staying reachable from the panels. A
//! session never seen playing does not come on. The clock is the caller's, so
//! the rule is the same in every test.

// -- Std Imports --
use std::collections::HashMap;
use std::time::Duration;

// -- Crate Imports --
use crate::config::MediaLinger;
use crate::ui::Playback;

/// How long a paused player stays on the bar by default.
pub(in crate::app) const PAUSED_STAY: Duration = Duration::from_secs(10 * 60);

/// What has been seen of each session: it played, and since when it has not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct Linger {
    /// A session seen playing, and the moment it stopped, while it has.
    played: HashMap<u64, Option<Duration>>,
}

impl Linger {
    /// Take the sessions as they are at `now`: one that plays is marked
    /// played, one that stopped is stamped once, one that left is forgotten.
    pub(in crate::app) fn observe(&mut self, sessions: &[(u64, Playback)], now: Duration) {
        self.played.retain(|token, _| sessions.iter().any(|(listed, _)| listed == token));
        for (token, playback) in sessions {
            match (playback, self.played.get(token)) {
                (Playback::Playing, _) => {
                    self.played.insert(*token, None);
                }
                (_, Some(None)) => {
                    self.played.insert(*token, Some(now));
                }
                _ => {}
            }
        }
    }

    /// Whether the session `token` stays on the bar at `now`.
    pub(in crate::app) fn shows(&self, token: u64, linger: MediaLinger, now: Duration) -> bool {
        match self.played.get(&token) {
            None => false,
            Some(None) => true,
            Some(Some(stopped)) => match linger {
                MediaLinger::UntilClosed => true,
                MediaLinger::Off => false,
                MediaLinger::TenMinutes => now.saturating_sub(*stopped) < PAUSED_STAY,
            },
        }
    }

    /// When the bar next changes on its own: the soonest a paused session's
    /// stay ends, if any.
    pub(in crate::app) fn next_leave(&self, linger: MediaLinger) -> Option<Duration> {
        if linger != MediaLinger::TenMinutes {
            return None;
        }
        self.played.values().flatten().map(|stopped| *stopped + PAUSED_STAY).min()
    }
}

/// The session the bar shows: Windows' current one, unless its player is
/// hidden or its stay is over.
pub(in crate::app) fn bar_session(
    current: Option<u64>,
    linger: &Linger,
    setting: MediaLinger,
    hidden: impl Fn(u64) -> bool,
    now: Duration,
) -> Option<u64> {
    current.filter(|token| !hidden(*token) && linger.shows(*token, setting, now))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Linger, PAUSED_STAY, bar_session};
    use crate::config::MediaLinger;
    use crate::ui::Playback;
    use std::time::Duration;

    fn minutes(minutes: u64) -> Duration {
        Duration::from_secs(minutes * 60)
    }

    #[test]
    fn a_paused_player_leaves_the_bar_ten_minutes_after_it_paused() {
        let mut linger = Linger::default();
        linger.observe(&[(1, Playback::Playing)], minutes(0));
        assert!(linger.shows(1, MediaLinger::TenMinutes, minutes(0)));
        linger.observe(&[(1, Playback::Paused)], minutes(3));
        linger.observe(&[(1, Playback::Paused)], minutes(8));
        assert!(linger.shows(1, MediaLinger::TenMinutes, minutes(12)), "the first pause counts");
        assert!(!linger.shows(1, MediaLinger::TenMinutes, minutes(3) + PAUSED_STAY));
        assert_eq!(linger.next_leave(MediaLinger::TenMinutes), Some(minutes(13)));
        assert!(linger.shows(1, MediaLinger::UntilClosed, minutes(500)));
        assert!(!linger.shows(1, MediaLinger::Off, minutes(3)));
        assert_eq!(linger.next_leave(MediaLinger::UntilClosed), None);
        linger.observe(&[(1, Playback::Playing)], minutes(30));
        assert!(linger.shows(1, MediaLinger::TenMinutes, minutes(30)), "playing again brings it back");
        assert_eq!(linger.next_leave(MediaLinger::TenMinutes), None);
    }

    #[test]
    fn a_session_never_seen_playing_stays_off_and_one_that_left_is_forgotten() {
        let mut linger = Linger::default();
        linger.observe(&[(1, Playback::Paused), (2, Playback::Playing)], minutes(0));
        assert!(!linger.shows(1, MediaLinger::UntilClosed, minutes(0)));
        assert!(linger.shows(2, MediaLinger::TenMinutes, minutes(0)));
        linger.observe(&[(1, Playback::Paused)], minutes(1));
        assert!(!linger.shows(2, MediaLinger::UntilClosed, minutes(1)), "closed: forgotten");
    }

    #[test]
    fn the_bar_follows_the_current_session_unless_its_player_is_hidden() {
        let mut linger = Linger::default();
        linger.observe(&[(1, Playback::Playing), (2, Playback::Playing)], minutes(0));
        let none_hidden = |_: u64| false;
        assert_eq!(bar_session(Some(2), &linger, MediaLinger::TenMinutes, none_hidden, minutes(0)), Some(2));
        assert_eq!(bar_session(Some(2), &linger, MediaLinger::TenMinutes, |token| token == 2, minutes(0)), None);
        assert_eq!(bar_session(None, &linger, MediaLinger::TenMinutes, none_hidden, minutes(0)), None);
    }
}
