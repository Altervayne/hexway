//! The calendar's sense of now: the local day, minute and offset at each of
//! the clock's ticks and what moved between two, a moved offset counting as
//! a new zone as Windows' own notice does; and the local moment with its
//! offset from UTC, read to the quarter hour.

// -- Std Imports --
use std::time::{SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::CalendarState;
use crate::calendar::{CivilDate, RegionalFormat, WallTime};
use crate::platform::{LocalTime, current_local_time};
use crate::ui::{CalendarNow, ClockReading};

/// The local time as the bars read it.
pub(in crate::app::state) fn clock_reading() -> ClockReading {
    let time = current_local_time();
    ClockReading {
        hour: time.hour,
        minute: time.minute,
        second: time.second,
        day: time.day,
        month: time.month,
        day_of_week: time.day_of_week,
    }
}

/// The local day, minute and offset from UTC at one tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Moment {
    pub(super) today: CivilDate,
    pub(super) minute: u32,
    pub(super) offset: i64,
}

/// What moved between the last tick and this one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct MomentChange {
    /// No tick was seen before this one.
    pub(super) first: bool,
    pub(super) day_turned: bool,
    pub(super) zone_moved: bool,
    pub(super) minute_moved: bool,
}

impl MomentChange {
    /// Whether the clock's card, its date, its week and its world clocks, may
    /// say something else now.
    pub(super) fn moves_clock_card(self) -> bool {
        self.day_turned || self.minute_moved || self.zone_moved
    }
}

impl CalendarState {
    /// Take the tick at `now`: what moved since the last one, a moved offset
    /// counting as a new zone.
    pub(super) fn moment_ticked(&mut self, now: Moment) -> MomentChange {
        let change = match self.last {
            None => MomentChange {
                first: true,
                minute_moved: true,
                ..MomentChange::default()
            },
            Some(last) => MomentChange {
                first: false,
                day_turned: last.today != now.today,
                zone_moved: last.offset != now.offset,
                minute_moved: last.minute != now.minute,
            },
        };
        self.last = Some(now);
        if change.zone_moved {
            self.zone_epoch += 1;
        }
        change
    }

    /// Windows said the clock, the zone or the region changed: a new zone,
    /// and the next tick starts afresh.
    pub(super) fn time_changed(&mut self, region: RegionalFormat) {
        self.region = region;
        self.zone_epoch += 1;
        self.last = None;
    }
}

/// The local moment now and the local offset from UTC, in seconds.
pub(in crate::app::state) fn local_moment() -> Option<(CalendarNow, i64)> {
    let utc = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    moment_at(&current_local_time(), utc)
}

/// The local moment `time` read at the UTC second `utc`, and the offset
/// between them.
pub(super) fn moment_at(time: &LocalTime, utc: i64) -> Option<(CalendarNow, i64)> {
    let today = CivilDate::new(i32::from(time.year), time.month, time.day)?;
    let second = u32::from(time.hour) * 3600 + u32::from(time.minute) * 60 + u32::from(time.second);
    let wall = WallTime { date: today, second }.wall_seconds();
    // Rounded to the quarter hour, the finest step any zone takes.
    let offset = ((wall - utc) as f64 / 900.0).round() as i64 * 900;
    Some((CalendarNow { today, second }, offset))
}
