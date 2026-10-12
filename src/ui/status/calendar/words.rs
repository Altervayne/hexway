//! The calendar panel's words: its own catalog keys and the dates it writes.
//! Day and month names are the clock's catalog lines; years and week numbers
//! are written as plain digits, never grouped, and times stay 24-hour.

// -- Crate Imports --
use crate::calendar::{CivilDate, Weekday};
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::ui::widgets::{DAY, MONTHS, MONTHS_SHORT, WEEKDAYS, WEEKDAYS_SHORT};

pub(in crate::ui) const HEADER: TemplateKey<4> =
    TemplateKey::new("calendar.header", ["weekday", "day", "month", "year"]);
pub(in crate::ui) const MONTH_YEAR: TemplateKey<2> =
    TemplateKey::new("calendar.month_year", ["month", "year"]);
pub(in crate::ui) const DAY_LINE: TemplateKey<3> =
    TemplateKey::new("calendar.day_line", ["weekday", "day", "month"]);
pub(in crate::ui) const SHORT_DAY: TemplateKey<3> =
    TemplateKey::new("calendar.short_day", ["weekday_short", "day", "month_short"]);
pub(in crate::ui) const SHORT_DATE: TemplateKey<2> =
    TemplateKey::new("calendar.short_date", ["day", "month_short"]);
pub(in crate::ui) const TODAY: TextKey = TextKey::new("calendar.today");
pub(in crate::ui) const ALL_DAY: TextKey = TextKey::new("calendar.all_day");
pub(in crate::ui) const NOW: TextKey = TextKey::new("calendar.now");
pub(in crate::ui) const IN_MINUTES: TemplateKey<1> =
    TemplateKey::new("calendar.in_minutes", ["minutes"]);
pub(in crate::ui) const NO_EVENTS: TextKey = TextKey::new("calendar.no_events");
pub(in crate::ui) const NOTHING_ELSE: TextKey = TextKey::new("calendar.nothing_else");
pub(in crate::ui) const NEXT: TemplateKey<3> =
    TemplateKey::new("calendar.next", ["day", "time", "title"]);
pub(in crate::ui) const SOURCE: TemplateKey<2> =
    TemplateKey::new("calendar.source", ["file", "date"]);
pub(in crate::ui) const STALE: TemplateKey<2> = TemplateKey::new("calendar.stale", ["file", "date"]);
pub(in crate::ui) const ADD_FILE: TextKey = TextKey::new("calendar.add_file");
pub(in crate::ui) const MISSING: TemplateKey<1> = TemplateKey::new("calendar.missing", ["file"]);
pub(in crate::ui) const UNREADABLE: TemplateKey<1> =
    TemplateKey::new("calendar.unreadable", ["file"]);
pub(in crate::ui) const CHOOSE: TextKey = TextKey::new("calendar.choose");
pub(in crate::ui) const ZONE_UNKNOWN: TextKey = TextKey::new("calendar.zone_unknown");
pub(in crate::ui) const REPEATS_ONCE: TextKey = TextKey::new("calendar.repeats_once");
pub(in crate::ui) const NO_TITLE: TextKey = TextKey::new("calendar.no_title");
pub(in crate::ui) const IN_USE: TemplateKey<1> = TemplateKey::new("calendar.in_use", ["file"]);
pub(in crate::ui) const DETAILS: TemplateKey<2> =
    TemplateKey::new("calendar.details", ["time", "location"]);
pub(in crate::ui) const RANGE: TemplateKey<2> = TemplateKey::new("calendar.range", ["start", "end"]);
pub(in crate::ui) const WORLD_TOMORROW: TemplateKey<1> =
    TemplateKey::new("calendar.world_tomorrow", ["place"]);
pub(in crate::ui) const WORLD_YESTERDAY: TemplateKey<1> =
    TemplateKey::new("calendar.world_yesterday", ["place"]);

/// The weekday initials, Monday first, as `Weekday` counts them.
pub(in crate::ui) const INITIALS: [TextKey; 7] = [
    TextKey::new("calendar.weekday_initial.monday"),
    TextKey::new("calendar.weekday_initial.tuesday"),
    TextKey::new("calendar.weekday_initial.wednesday"),
    TextKey::new("calendar.weekday_initial.thursday"),
    TextKey::new("calendar.weekday_initial.friday"),
    TextKey::new("calendar.weekday_initial.saturday"),
    TextKey::new("calendar.weekday_initial.sunday"),
];

/// The clock's tables count weekdays from Sunday.
fn sunday_first(weekday: Weekday) -> usize {
    (usize::from(weekday.index()) + 1) % 7
}

fn day_of(catalog: &Catalog, date: CivilDate) -> String {
    catalog.count(DAY, usize::from(date.day), [])
}

fn month_of(date: CivilDate) -> usize {
    usize::from(date.month.clamp(1, 12) - 1)
}

/// "Sunday, 11 October 2026", the year as plain digits.
pub(in crate::ui) fn header_date(catalog: &Catalog, date: CivilDate) -> String {
    let weekday = catalog.text(WEEKDAYS[sunday_first(date.weekday())]);
    let month = catalog.text(MONTHS[month_of(date)]);
    catalog.fill(HEADER, [weekday, &day_of(catalog, date), month, &date.year.to_string()])
}

/// The header's date in `room`: in full, or with the weekday short when the
/// full one does not fit, as `measure` sizes it.
pub(in crate::ui) fn header_fitting(
    catalog: &Catalog,
    date: CivilDate,
    room: f32,
    measure: &dyn Fn(&str) -> f32,
) -> String {
    let full = header_date(catalog, date);
    if measure(&full) <= room {
        return full;
    }
    let weekday = catalog.text(WEEKDAYS_SHORT[sunday_first(date.weekday())]);
    let month = catalog.text(MONTHS[month_of(date)]);
    catalog.fill(HEADER, [weekday, &day_of(catalog, date), month, &date.year.to_string()])
}

/// An event's title, or the words for one without.
pub fn event_title(catalog: &Catalog, title: String) -> String {
    if title.is_empty() {
        catalog.text(NO_TITLE).to_owned()
    } else {
        title
    }
}

/// "October 2026", the year as plain digits.
pub(in crate::ui) fn month_title(catalog: &Catalog, year: i32, month: u8) -> String {
    let name = catalog.text(MONTHS[usize::from(month.clamp(1, 12) - 1)]);
    catalog.fill(MONTH_YEAR, [name, &year.to_string()])
}

/// "Tuesday 6 October", for the agenda's day line.
pub(in crate::ui) fn day_line(catalog: &Catalog, date: CivilDate) -> String {
    let weekday = catalog.text(WEEKDAYS[sunday_first(date.weekday())]);
    let month = catalog.text(MONTHS[month_of(date)]);
    catalog.fill(DAY_LINE, [weekday, &day_of(catalog, date), month])
}

/// "Tue 13 Oct".
pub(in crate::ui) fn short_day(catalog: &Catalog, date: CivilDate) -> String {
    let weekday = catalog.text(WEEKDAYS_SHORT[sunday_first(date.weekday())]);
    let month = catalog.text(MONTHS_SHORT[month_of(date)]);
    catalog.fill(SHORT_DAY, [weekday, &day_of(catalog, date), month])
}

/// "3 Oct".
pub(in crate::ui) fn short_date(catalog: &Catalog, date: CivilDate) -> String {
    let month = catalog.text(MONTHS_SHORT[month_of(date)]);
    catalog.fill(SHORT_DATE, [&day_of(catalog, date), month])
}

/// A month's full name.
pub(in crate::ui) fn month_name(catalog: &Catalog, month: u8) -> &str {
    catalog.text(MONTHS[usize::from(month.clamp(1, 12) - 1)])
}

/// A world clock's place, with "tomorrow" or "yesterday" when its date is not
/// the local one.
pub(in crate::ui) fn world_place(clock: &super::WorldClockLine, catalog: &Catalog) -> String {
    match clock.time.days_from_local {
        0 => clock.name.clone(),
        days if days > 0 => catalog.fill(WORLD_TOMORROW, [&clock.name]),
        _ => catalog.fill(WORLD_YESTERDAY, [&clock.name]),
    }
}

/// A time of day as 24-hour digits.
pub(in crate::ui) fn time_text(hour: u32, minute: u32) -> String {
    format!("{hour:02}:{minute:02}")
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{day_line, header_date, month_title, short_date, short_day};
    use crate::calendar::CivilDate;
    use crate::locale::Catalog;

    #[test]
    fn dates_read_in_each_language_with_plain_years() {
        let date = CivilDate::new(2026, 10, 1).expect("a date");
        let english = Catalog::english();
        assert_eq!(header_date(english, date), "Thursday, 1 October 2026");
        assert_eq!(month_title(english, 2026, 10), "October 2026");
        assert_eq!(short_day(english, date), "Thu 1 Oct");
        assert_eq!(short_date(english, date), "1 Oct");
        assert_eq!(day_line(english, date), "Thursday 1 October");
        let french = Catalog::bundled("fr").expect("bundled");
        assert_eq!(header_date(french, date), "jeudi 1er octobre 2026");
        assert_eq!(month_title(french, 2026, 10), "octobre 2026");
        assert!(!month_title(french, 2026, 10).contains('\u{a0}'));
    }
}
