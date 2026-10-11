//! What the calendar's tests share: stopwatches that never move or move on
//! each read, zones with fixed summer rules, a provider that knows a few ids
//! as Windows would answer them, and a file's own Paris zone.

// -- Std Imports --
use std::cell::Cell;
use std::time::Duration;

// -- Crate Imports --
use super::budget::Stopwatch;
use super::civil::{CivilDate, WallTime, Weekday, days_in_month};
use super::ics::{ObservanceRecord, ZoneRecord};
use super::zone::{FixedOffset, ZoneProvider, ZoneRules};

/// A stopwatch that moves on by `tick` each time it is read.
pub struct SlowClock {
    pub now: Cell<Duration>,
    pub tick: Duration,
}

impl Stopwatch for SlowClock {
    fn elapsed(&self) -> Duration {
        self.now.set(self.now.get() + self.tick);
        self.now.get()
    }
}

/// A stopwatch that never moves.
pub struct StoppedClock;

impl Stopwatch for StoppedClock {
    fn elapsed(&self) -> Duration {
        Duration::ZERO
    }
}

/// The wall time of `year`-`month`-`day` at `hour`:`minute`.
pub fn wall(year: i32, month: u8, day: u8, hour: u32, minute: u32) -> i64 {
    WallTime {
        date: CivilDate::new(year, month, day).expect("a date"),
        second: hour * 3600 + minute * 60,
    }
    .wall_seconds()
}

/// The last Sunday of `month` in `year`.
fn last_sunday(year: i32, month: u8) -> CivilDate {
    let last = CivilDate::new(year, month, days_in_month(year, month)).expect("a date");
    last.add_days(-last.weekday().days_after(Weekday::Sunday))
        .expect("a date")
}

/// A zone at `standard` seconds east with an hour more in summer: European
/// rules (the last Sundays of March and October at 01:00 UTC) or North
/// American ones (the second Sunday of March to the first of November, at
/// 02:00 local).
pub struct SummerZone {
    pub standard: i32,
    pub european: bool,
}

impl ZoneRules for SummerZone {
    fn offset_at(&self, instant: i64) -> i32 {
        let Some(wall) = WallTime::from_wall_seconds(instant) else {
            return self.standard;
        };
        let year = wall.date.year;
        let (summer_start, summer_end) = if self.european {
            let change = |date: CivilDate| WallTime::midnight(date).wall_seconds() + 3600;
            (change(last_sunday(year, 3)), change(last_sunday(year, 10)))
        } else {
            let first_sunday = |month: u8| {
                let first = CivilDate::new(year, month, 1).expect("a date");
                first
                    .add_days(Weekday::Sunday.days_after(first.weekday()))
                    .expect("a date")
            };
            let change = |date: CivilDate, offset: i32| {
                WallTime::midnight(date).wall_seconds() + 7200 - i64::from(offset)
            };
            (
                change(first_sunday(3).add_days(7).expect("a date"), self.standard),
                change(first_sunday(11), self.standard + 3600),
            )
        };
        if (summer_start..summer_end).contains(&instant) {
            self.standard + 3600
        } else {
            self.standard
        }
    }
}

/// A provider that knows a few ids, its local zone one of them. Mexico City
/// is fixed at UTC-6, as it is since 2022, whatever an older file says.
pub struct FakeZones {
    pub local: &'static str,
}

impl ZoneProvider for FakeZones {
    fn resolve(&self, id: &str) -> Option<Box<dyn ZoneRules>> {
        match id {
            "Europe/Paris" | "Romance Standard Time" => Some(Box::new(SummerZone {
                standard: 3600,
                european: true,
            })),
            "America/New_York" | "Eastern Standard Time" => Some(Box::new(SummerZone {
                standard: -5 * 3600,
                european: false,
            })),
            "America/Mexico_City" => Some(Box::new(FixedOffset(-6 * 3600))),
            "Asia/Tokyo" => Some(Box::new(FixedOffset(9 * 3600))),
            "Pacific/Honolulu" => Some(Box::new(FixedOffset(-10 * 3600))),
            "Pacific/Kiritimati" => Some(Box::new(FixedOffset(14 * 3600))),
            "UTC" => Some(Box::new(FixedOffset(0))),
            _ => None,
        }
    }

    fn local(&self) -> Box<dyn ZoneRules> {
        self.resolve(self.local).expect("a known local zone")
    }
}

/// A Paris zone as a file writes it, under an id no provider knows.
pub fn paris_record() -> ZoneRecord {
    ZoneRecord {
        id: "Custom Paris".to_owned(),
        observances: vec![
            ObservanceRecord {
                start: Some(wall(1996, 10, 27, 3, 0)),
                offset_from: Some(7200),
                offset_to: Some(3600),
                rule: Some("FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU".to_owned()),
                extra_onsets: Vec::new(),
            },
            ObservanceRecord {
                start: Some(wall(1981, 3, 29, 2, 0)),
                offset_from: Some(3600),
                offset_to: Some(7200),
                rule: Some("FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU".to_owned()),
                extra_onsets: Vec::new(),
            },
        ],
    }
}
