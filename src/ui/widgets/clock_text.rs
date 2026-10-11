//! The clock's words: every day and month name, short and console form
//! included, and every date layout, are catalog lines, so no name is ever cut
//! or cased in code and each language writes its own ("1er", "05/10", "LUN").
//! The time stays 24-hour digits in every language.

// -- Crate Imports --
use crate::locale::{Catalog, PluralKey, TemplateKey, TextKey};
use crate::ui::bar::BarSpec;

/// Day names, Sunday first, as `ClockReading::day_of_week` counts them; the
/// short names below follow the same order.
pub(in crate::ui) const WEEKDAYS: [TextKey; 7] = [
    TextKey::new("clock.weekday.sunday"),
    TextKey::new("clock.weekday.monday"),
    TextKey::new("clock.weekday.tuesday"),
    TextKey::new("clock.weekday.wednesday"),
    TextKey::new("clock.weekday.thursday"),
    TextKey::new("clock.weekday.friday"),
    TextKey::new("clock.weekday.saturday"),
];
pub(in crate::ui) const WEEKDAYS_SHORT: [TextKey; 7] = [
    TextKey::new("clock.weekday_short.sunday"),
    TextKey::new("clock.weekday_short.monday"),
    TextKey::new("clock.weekday_short.tuesday"),
    TextKey::new("clock.weekday_short.wednesday"),
    TextKey::new("clock.weekday_short.thursday"),
    TextKey::new("clock.weekday_short.friday"),
    TextKey::new("clock.weekday_short.saturday"),
];
const WEEKDAYS_CONSOLE: [TextKey; 7] = [
    TextKey::new("clock.weekday_console.sunday"),
    TextKey::new("clock.weekday_console.monday"),
    TextKey::new("clock.weekday_console.tuesday"),
    TextKey::new("clock.weekday_console.wednesday"),
    TextKey::new("clock.weekday_console.thursday"),
    TextKey::new("clock.weekday_console.friday"),
    TextKey::new("clock.weekday_console.saturday"),
];
pub(in crate::ui) const MONTHS: [TextKey; 12] = [
    TextKey::new("clock.month.january"),
    TextKey::new("clock.month.february"),
    TextKey::new("clock.month.march"),
    TextKey::new("clock.month.april"),
    TextKey::new("clock.month.may"),
    TextKey::new("clock.month.june"),
    TextKey::new("clock.month.july"),
    TextKey::new("clock.month.august"),
    TextKey::new("clock.month.september"),
    TextKey::new("clock.month.october"),
    TextKey::new("clock.month.november"),
    TextKey::new("clock.month.december"),
];
pub(in crate::ui) const MONTHS_SHORT: [TextKey; 12] = [
    TextKey::new("clock.month_short.january"),
    TextKey::new("clock.month_short.february"),
    TextKey::new("clock.month_short.march"),
    TextKey::new("clock.month_short.april"),
    TextKey::new("clock.month_short.may"),
    TextKey::new("clock.month_short.june"),
    TextKey::new("clock.month_short.july"),
    TextKey::new("clock.month_short.august"),
    TextKey::new("clock.month_short.september"),
    TextKey::new("clock.month_short.october"),
    TextKey::new("clock.month_short.november"),
    TextKey::new("clock.month_short.december"),
];

pub(in crate::ui) const DAY: PluralKey<0> = PluralKey::new("clock.day", []);
const DATE_DOCKED: TemplateKey<3> =
    TemplateKey::new("clock.date_docked", ["weekday_short", "day", "month_short"]);
const DATE_WIDE: TemplateKey<3> = TemplateKey::new("clock.date_wide", ["weekday", "day", "month"]);
const DATE_CONSOLE: TemplateKey<3> = TemplateKey::new(
    "clock.date_console",
    ["weekday_console", "day_padded", "month_padded"],
);
const SLIM_DATE: TemplateKey<2> =
    TemplateKey::new("clock.slim_date", ["day_padded", "month_padded"]);

/// The local wall-clock time and date, as the bar receives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockReading {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub day: u8,
    /// 1 for January.
    pub month: u8,
    /// 0 for Sunday.
    pub day_of_week: u8,
}

/// The lines a clock shows. `extra` is the slim column's third line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) struct ClockLines {
    pub(in crate::ui) time: String,
    pub(in crate::ui) date: String,
    pub(in crate::ui) extra: Option<String>,
}

/// What a clock on this bar shows for `reading` in `catalog`'s language, or
/// the empty form before the first reading.
pub(in crate::ui) fn clock_lines(
    reading: Option<ClockReading>,
    spec: &BarSpec,
    catalog: &Catalog,
) -> ClockLines {
    let Some(reading) = reading else {
        return ClockLines {
            time: "--:--".to_owned(),
            date: String::new(),
            extra: None,
        };
    };
    let console = spec.is_console();
    let weekday_index = usize::from(reading.day_of_week % 7);
    let month_index = usize::from(reading.month.clamp(1, 12) - 1);
    let short_weekday = if console {
        catalog.text(WEEKDAYS_CONSOLE[weekday_index])
    } else {
        catalog.text(WEEKDAYS_SHORT[weekday_index])
    };
    let day_padded = format!("{:02}", reading.day);
    let month_padded = format!("{:02}", reading.month);
    let minutes = format!("{:02}:{:02}", reading.hour, reading.minute);
    let with_seconds = format!("{minutes}:{:02}", reading.second);

    if spec.is_slim() {
        return ClockLines {
            time: minutes,
            date: short_weekday.to_owned(),
            extra: Some(catalog.fill(SLIM_DATE, [&day_padded, &month_padded])),
        };
    }
    let time = if spec.shows_seconds() {
        with_seconds
    } else {
        minutes
    };
    let day = catalog.count(DAY, usize::from(reading.day), []);
    let date = match (console, spec.is_wide()) {
        (true, _) => catalog.fill(DATE_CONSOLE, [short_weekday, &day_padded, &month_padded]),
        (false, true) => catalog.fill(
            DATE_WIDE,
            [
                catalog.text(WEEKDAYS[weekday_index]),
                &day,
                catalog.text(MONTHS[month_index]),
            ],
        ),
        (false, false) => catalog.fill(
            DATE_DOCKED,
            [short_weekday, &day, catalog.text(MONTHS_SHORT[month_index])],
        ),
    };
    ClockLines {
        time,
        date,
        extra: None,
    }
}
