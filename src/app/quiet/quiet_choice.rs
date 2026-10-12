//! How long Quiet mode lasts when it is turned on: half an hour, an hour,
//! until 08:00 tomorrow, or until the person turns it off. Each is turned
//! into an instant when chosen; tomorrow's hour goes through the local zone's
//! rules at that hour, so a daylight change in between is honoured.

// -- Crate Imports --
use crate::calendar::{SECONDS_PER_DAY, ZoneRules, wall_of_instant};
use crate::config::QuietUntil;

/// The local hour "until tomorrow" ends on.
pub(in crate::app) const TOMORROW_HOUR: i64 = 8;

/// A length the person picks for Quiet mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum QuietChoice {
    HalfHour,
    Hour,
    UntilTomorrow,
    UntilOff,
}

impl QuietChoice {
    pub(in crate::app) const ALL: [QuietChoice; 4] =
        [QuietChoice::HalfHour, QuietChoice::Hour, QuietChoice::UntilTomorrow, QuietChoice::UntilOff];

    /// When Quiet mode chosen at `now` ends, with `local` the zone's rules.
    pub(in crate::app) fn end(self, now: i64, local: &dyn ZoneRules) -> QuietUntil {
        match self {
            QuietChoice::HalfHour => QuietUntil::At(now + 30 * 60),
            QuietChoice::Hour => QuietUntil::At(now + 60 * 60),
            QuietChoice::UntilTomorrow => QuietUntil::At(tomorrow_at(now, TOMORROW_HOUR, local)),
            QuietChoice::UntilOff => QuietUntil::ByHand,
        }
    }
}

/// The instant `hour`:00 falls on tomorrow, local time, from `now` in
/// seconds since 1970 UTC: the wall time read with the offset in force then.
pub(in crate::app) fn tomorrow_at(now: i64, hour: i64, local: &dyn ZoneRules) -> i64 {
    let today = wall_of_instant(local, now).div_euclid(SECONDS_PER_DAY);
    let wall = (today + 1) * SECONDS_PER_DAY + hour * 3600;
    let guess = wall - i64::from(local.offset_at(now));
    wall - i64::from(local.offset_at(guess))
}
