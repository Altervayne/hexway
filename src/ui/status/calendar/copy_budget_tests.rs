//! The calendar panel's words in every shipped language, measured with the
//! real fonts: the header's date beside the time over every weekday, day and
//! month (the weekday short where the full date does not fit), the month's
//! title before the arrows, the weekday initials and week numbers in their
//! columns, the agenda's day line, pills, all-day tag, next event, foot,
//! trouble lines and an event's flags, and a world clock's line. English
//! holds the budgets exactly; every other language keeps a DIP to spare. The
//! pseudo-locale is held to the pills, which grow and push the title's trim;
//! its stretched initials trim in their cells.

// -- Crate Imports --
use super::draw::HEADER_GAP;
use super::geometry::{CELL_WIDTH, ICON_BUTTON, WEEK_COLUMN, WIDTH};
use super::words::{
    ADD_FILE, ALL_DAY, CHOOSE, INITIALS, IN_MINUTES, IN_USE, MISSING, NEXT, NO_TITLE, NOW, REPEATS_ONCE,
    SOURCE, STALE, UNREADABLE, WORLD_TOMORROW, ZONE_UNKNOWN, day_line, header_fitting, month_title,
    short_date, short_day,
};
use crate::calendar::CivilDate;
use crate::locale::{Catalog, PSEUDO_TAG, offered_languages};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::copy::{console_upper, offset_hours};

/// The content's width, and the room the pills, a world clock and the next
/// event take at most.
const CONTENT: f32 = WIDTH - 28.0;
const PILL_CAP: f32 = 120.0;
const NEXT_ROOM: f32 = 294.0;
/// The widest time the header shows.
const WIDEST_TIME: &str = "23:59:59";
/// A calendar file's usual name.
const FILE: &str = "events.ics";

/// Every shipped catalog, with the room it must leave.
fn shipped() -> Vec<(&'static Catalog, f32)> {
    offered_languages()
        .map(|tag| (Catalog::bundled(tag).expect("bundled"), if tag == "en" { 0.0 } else { 1.0 }))
        .collect()
}

/// One day of every month on every weekday it can fall on, and every day
/// number: each name and number the panel writes.
fn dates() -> Vec<CivilDate> {
    let mut dates = Vec::new();
    for year in [2026, 2027] {
        for month in 1..=12u8 {
            for day in 1..=31u8 {
                if let Some(date) = CivilDate::new(year, month, day) {
                    dates.push(date);
                }
            }
        }
    }
    dates
}

#[test]
fn the_panels_words_fit_their_slots_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    for (catalog, spare) in shipped() {
        let tag = catalog.tag();
        let measure = |text: &str, style| context.measure_text(text, style).width + spare;
        let time = measure(WIDEST_TIME, TextStyle::Answer);
        let title_room = CONTENT - 2.0 * ICON_BUTTON - 4.0 - 16.0 - 8.0;
        for date in dates() {
            let strong = |text: &str| measure(text, TextStyle::BodyStrong);
            let header = header_fitting(catalog, date, CONTENT - HEADER_GAP - time, &strong);
            let width = strong(&header);
            assert!(width + HEADER_GAP + time <= CONTENT, "{tag} {header:?}: {width} beside {time}");
            let upper = console_upper(&day_line(catalog, date));
            assert!(measure(&upper, TextStyle::Label) <= CONTENT, "{tag} {upper:?}");
            let source = catalog.fill(STALE, [FILE, &short_date(catalog, date)]);
            assert!(measure(&source, TextStyle::Caption) <= CONTENT, "{tag} {source:?}");
            let updated = catalog.fill(SOURCE, [FILE, &short_date(catalog, date)]);
            assert!(measure(&updated, TextStyle::Caption) <= CONTENT, "{tag} {updated:?}");
            let next = catalog.fill(NEXT, [&short_day(catalog, date), "23:59", ""]);
            assert!(measure(&next, TextStyle::Caption) <= NEXT_ROOM, "{tag} {next:?}");
        }
        for month in 1..=12u8 {
            let title = month_title(catalog, 2026, month);
            assert!(measure(&title, TextStyle::BodyStrong) <= title_room, "{tag} {title:?}");
        }
        for text in [ADD_FILE, CHOOSE, ZONE_UNKNOWN, REPEATS_ONCE, NO_TITLE] {
            let text = catalog.text(text);
            assert!(measure(text, TextStyle::Caption) <= CONTENT, "{tag} {text:?}");
        }
        for key in [MISSING, UNREADABLE, IN_USE] {
            let text = catalog.fill(key, [FILE]);
            assert!(measure(&text, TextStyle::Caption) <= CONTENT, "{tag} {text:?}");
        }
        let all_day = catalog.text(ALL_DAY);
        assert!(measure(all_day, TextStyle::Caption) <= PILL_CAP, "{tag} {all_day:?}");
        let place = catalog.fill(WORLD_TOMORROW, ["Johannesburg"]);
        let world = measure("23:59", TextStyle::Caption)
            + measure(&place, TextStyle::Caption)
            + measure(&offset_hours(-10 * 3600 - 1800, catalog), TextStyle::Caption)
            + 12.0;
        assert!(world <= CONTENT, "{tag} a world clock's line takes {world}");
    }
}

#[test]
fn the_columns_and_pills_hold_in_every_catalog_and_the_pseudo_locale() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let catalogs = offered_languages()
        .chain([PSEUDO_TAG])
        .map(|tag| Catalog::bundled(tag).expect("bundled"));
    for catalog in catalogs {
        let tag = catalog.tag();
        let measure = |text: &str, style| context.measure_text(text, style).width;
        for initial in INITIALS.iter().filter(|_| tag != PSEUDO_TAG) {
            let text = console_upper(catalog.text(*initial));
            assert!(measure(&text, TextStyle::Label) <= CELL_WIDTH - 8.0, "{tag} {text:?}");
        }
        assert!(measure("53", TextStyle::Label) <= WEEK_COLUMN - 4.0);
        let mut pills: Vec<String> = (1..=60).map(|minutes| catalog.fill(IN_MINUTES, [&minutes.to_string()])).collect();
        pills.push(catalog.text(NOW).to_owned());
        for pill in pills {
            let width = measure(&pill, TextStyle::Caption) + 16.0;
            assert!(width <= PILL_CAP, "{tag} {pill:?}: {width}");
        }
    }
}
