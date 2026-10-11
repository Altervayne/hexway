//! Date and time answers at a fixed moment, Sunday 11 October 2026 at noon
//! UTC, in English and French, against zones and regional formats given by
//! the test.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use super::{Answer, AnswerSources, Moment, moment_answer};
use crate::calendar::{DateOrder, FixedOffset, RegionalFormat, WeekRule, ZoneProvider, ZoneRules};
use crate::locale::Catalog;

/// Sunday 11 October 2026, 12:00 UTC.
const NOON: i64 = 1_791_720_000;

/// The local zone is UTC; Tokyo and Paris (in its summer) are known.
struct TestZones;

impl ZoneProvider for TestZones {
    fn resolve(&self, id: &str) -> Option<Box<dyn ZoneRules>> {
        match id {
            "Asia/Tokyo" => Some(Box::new(FixedOffset(9 * 3600))),
            "Europe/Paris" => Some(Box::new(FixedOffset(2 * 3600))),
            "Asia/Kolkata" => Some(Box::new(FixedOffset(5 * 3600 + 1800))),
            "America/New_York" => Some(Box::new(FixedOffset(-4 * 3600))),
            _ => None,
        }
    }

    fn local(&self) -> Box<dyn ZoneRules> {
        Box::new(FixedOffset(0))
    }
}

fn sources(date_order: DateOrder) -> AnswerSources {
    AnswerSources {
        zones: Rc::new(TestZones),
        region: RegionalFormat {
            weeks: WeekRule::ISO,
            date_order,
        },
    }
}

fn asked(query: &str, language: &str, now: i64, date_order: DateOrder) -> Option<Answer> {
    let catalog = Catalog::bundled(language).expect("bundled");
    let sources = sources(date_order);
    moment_answer(query, catalog, Moment { now, sources: &sources })
}

/// The echo and the value, in English, at noon.
fn english(query: &str) -> Option<(String, String)> {
    asked(query, "en", NOON, DateOrder::DayMonthYear).map(|answer| (answer.echo, answer.value))
}

fn french(query: &str) -> Option<(String, String)> {
    asked(query, "fr", NOON, DateOrder::DayMonthYear)
        .map(|answer| (answer.echo.replace('\u{a0}', " "), answer.value.replace('\u{a0}', " ")))
}

fn pair(echo: &str, value: &str) -> Option<(String, String)> {
    Some((echo.to_owned(), value.to_owned()))
}

#[test]
fn days_until_counts_to_the_next_time_a_date_comes() {
    assert_eq!(english("days until 24 Dec"), pair("Days until Thu 24 Dec 2026 =", "74 days"));
    assert_eq!(english("Days until December 24, 2026"), pair("Days until Thu 24 Dec 2026 =", "74 days"));
    assert_eq!(english("days until dec 24th"), pair("Days until Thu 24 Dec 2026 =", "74 days"));
    assert_eq!(english("days until 11 oct"), pair("Days until Sun 11 Oct 2026 =", "Today"));
    assert_eq!(english("days until 12 oct"), pair("Days until Mon 12 Oct 2026 =", "1 day"));
    assert_eq!(english("days until 10 oct"), pair("Days until Sun 10 Oct 2027 =", "364 days"));
    assert_eq!(english("days until 1 jan 2026"), pair("Days until Thu 1 Jan 2026 =", "283 days ago"));
    assert_eq!(english("days until 29 feb").map(|(echo, _)| echo).as_deref(), Some("Days until Tue 29 Feb 2028 ="));
    assert_eq!(
        french("jours avant le 24 d\u{e9}c."),
        pair("Jours avant le jeu. 24 d\u{e9}c. 2026 =", "74 jours")
    );
    assert_eq!(
        french("jours avant le 1er janvier 2027"),
        pair("Jours avant le ven. 1er janv. 2027 =", "82 jours")
    );
}

#[test]
fn numbers_alone_follow_the_regional_order_and_an_impossible_date_gives_nothing() {
    let day_first = asked("days until 03/04", "en", NOON, DateOrder::DayMonthYear).expect("an answer");
    assert_eq!(day_first.echo, "Days until Sat 3 Apr 2027 =");
    let month_first = asked("days until 03/04", "en", NOON, DateOrder::MonthDayYear).expect("an answer");
    assert_eq!(month_first.echo, "Days until Thu 4 Mar 2027 =");
    assert!(asked("days until 31/02", "en", NOON, DateOrder::DayMonthYear).is_none());
    assert!(asked("days until 24/12", "en", NOON, DateOrder::MonthDayYear).is_none());
    assert!(english("12/10").is_none(), "numbers alone stay arithmetic");
    assert!(english("10 km in mi").is_none());
    assert_eq!(english("2026-12-24"), pair("24 December 2026 =", "Thursday"));
}

#[test]
fn a_count_ahead_gives_the_date_it_reaches() {
    assert_eq!(english("in 90 days"), pair("In 90 days =", "Sat 9 Jan 2027"));
    assert_eq!(english("in 1 day"), pair("In 1 day =", "Mon 12 Oct 2026"));
    assert_eq!(english("in 2 weeks"), pair("In 2 weeks =", "Sun 25 Oct 2026"));
    assert_eq!(french("dans 90 jours"), pair("Dans 90 jours =", "sam. 9 janv. 2027"));
    assert!(english("in 99999999 days").is_none());
    assert!(english("in many days").is_none());
}

#[test]
fn weeks_count_as_the_regional_format_counts_them() {
    assert_eq!(english("week 42"), pair("Week 42 =", "Mon 12 Oct to Sun 18 Oct 2026"));
    assert_eq!(english("week 53 2026"), pair("Week 53 =", "Mon 28 Dec to Sun 3 Jan 2027"));
    assert!(english("week 54").is_none());
    assert_eq!(english("week"), pair("This week =", "Week 41"));
    assert_eq!(english("What week"), pair("This week =", "Week 41"));
    assert_eq!(french("quelle semaine"), pair("Cette semaine =", "Semaine 41"));
    assert_eq!(
        french("semaine 42"),
        pair("Semaine 42 =", "du lun. 12 oct. au dim. 18 oct. 2026")
    );
}

#[test]
fn a_date_alone_gives_its_weekday_and_french_years_stay_whole() {
    assert_eq!(english("1 Jan 2027"), pair("1 January 2027 =", "Friday"));
    assert_eq!(english("may 5"), pair("5 May 2027 =", "Wednesday"));
    assert_eq!(french("1er janvier 2027"), pair("1er janvier 2027 =", "vendredi"));
    assert_eq!(french("24 d\u{e9}cembre"), pair("24 d\u{e9}cembre 2026 =", "jeudi"));
    assert!(english("office 2016").is_none());
    assert!(english("word").is_none());
}

#[test]
fn the_time_in_a_place_says_its_day_when_it_is_not_ours() {
    assert_eq!(english("time in Tokyo"), pair("Time in Tokyo (UTC+9) =", "21:00"));
    assert_eq!(english("time in mumbai"), pair("Time in Mumbai (UTC+5:30) =", "17:30"));
    assert_eq!(english("time in Europe/Paris"), pair("Time in Europe/Paris (UTC+2) =", "14:00"));
    assert_eq!(french("heure \u{e0} New York"), pair("Heure \u{e0} New York (UTC-4) =", "08:00"));
    assert_eq!(french("heure a tokyo"), pair("Heure \u{e0} Tokyo (UTC+9) =", "21:00"));
    let late = asked("time in tokyo", "en", NOON + 11 * 3600, DateOrder::DayMonthYear).expect("an answer");
    assert_eq!(late.value, "08:00, tomorrow");
    let early = asked("time in new york", "en", NOON - 10 * 3600, DateOrder::DayMonthYear).expect("an answer");
    assert_eq!(early.value, "22:00, yesterday");
    assert!(english("time in Mars").is_none());
}
