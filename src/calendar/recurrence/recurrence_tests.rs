//! The repeat rules against hand-checked calendars: every supported part,
//! the month ends and leap days a rule must skip, `COUNT` and `UNTIL`
//! together, and the arithmetic jump against plain stepping.

// -- Crate Imports --
use super::{Expanded, RecurrenceRule, RuleEnd, WallRange, expand_rule, parse_rule};
use crate::calendar::budget::Budget;
use crate::calendar::test_support::StoppedClock;
use crate::calendar::civil::{CivilDate, SECONDS_PER_DAY, WallTime};

fn wall(year: i32, month: u8, day: u8, hour: u32) -> i64 {
    WallTime {
        date: CivilDate::new(year, month, day).expect("a date"),
        second: hour * 3600,
    }
    .wall_seconds()
}

fn shown(starts: &[i64]) -> Vec<String> {
    starts
        .iter()
        .map(|start| {
            let time = WallTime::from_wall_seconds(*start).expect("a wall time");
            format!(
                "{:04}-{:02}-{:02} {:02}",
                time.date.year,
                time.date.month,
                time.date.day,
                time.hour()
            )
        })
        .collect()
}

/// The starts `text` gives from `start` within the years `from` to `to`.
fn expanded(text: &str, start: i64, from: i32, to: i32) -> Vec<String> {
    let rule = parse_rule(text).expect("a rule");
    starts(&rule, start, from, to)
}

fn starts(rule: &RecurrenceRule, start: i64, from: i32, to: i32) -> Vec<String> {
    let until = rule.until.map(|end| match end {
        RuleEnd::Date(day) => (day + 1) * SECONDS_PER_DAY - 1,
        RuleEnd::Utc(wall) | RuleEnd::Wall(wall) => wall,
    });
    let keep = WallRange {
        first: wall(from, 1, 1, 0),
        last: wall(to, 12, 31, 23),
    };
    let mut budget = Budget::new(&StoppedClock, std::time::Duration::from_secs(2));
    match expand_rule(rule, start, until, keep, &mut budget) {
        Expanded::Starts(starts) => shown(&starts),
        other => panic!("{other:?}"),
    }
}

#[test]
fn daily_and_weekly_rules_step_by_their_interval_and_week_start() {
    let monday = wall(2026, 10, 5, 9);
    assert_eq!(
        expanded("FREQ=DAILY;INTERVAL=3;COUNT=3", monday, 2026, 2026),
        ["2026-10-05 09", "2026-10-08 09", "2026-10-11 09"]
    );
    assert_eq!(
        expanded("FREQ=WEEKLY;BYDAY=MO,FR;COUNT=4", monday, 2026, 2026),
        ["2026-10-05 09", "2026-10-09 09", "2026-10-12 09", "2026-10-16 09"]
    );
    // RFC 5545's WKST example: the week start decides which Sundays pair up.
    let tuesday = wall(1997, 8, 5, 9);
    assert_eq!(
        expanded("FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=MO", tuesday, 1997, 1997),
        ["1997-08-05 09", "1997-08-10 09", "1997-08-19 09", "1997-08-24 09"]
    );
    assert_eq!(
        expanded("FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=SU", tuesday, 1997, 1997),
        ["1997-08-05 09", "1997-08-17 09", "1997-08-19 09", "1997-08-31 09"]
    );
    assert_eq!(
        expanded("FREQ=DAILY;BYDAY=SA,SU;BYMONTH=10;COUNT=3", monday, 2026, 2026),
        ["2026-10-05 09", "2026-10-10 09", "2026-10-11 09"]
    );
}

#[test]
fn monthly_rules_skip_the_days_a_month_lacks_and_read_ordinals() {
    let thirty_first = wall(2026, 1, 31, 8);
    assert_eq!(
        expanded("FREQ=MONTHLY;COUNT=4", thirty_first, 2026, 2026),
        ["2026-01-31 08", "2026-03-31 08", "2026-05-31 08", "2026-07-31 08"]
    );
    assert_eq!(
        expanded("FREQ=MONTHLY;BYMONTHDAY=-1;COUNT=3", thirty_first, 2026, 2026),
        ["2026-01-31 08", "2026-02-28 08", "2026-03-31 08"]
    );
    let first = wall(2026, 10, 1, 9);
    assert_eq!(
        expanded("FREQ=MONTHLY;BYDAY=-1FR;COUNT=3", first, 2026, 2027),
        ["2026-10-01 09", "2026-10-30 09", "2026-11-27 09"]
    );
    assert_eq!(
        expanded("FREQ=MONTHLY;BYDAY=2TU;COUNT=3", first, 2026, 2027),
        ["2026-10-01 09", "2026-10-13 09", "2026-11-10 09"]
    );
    // Outlook's "last weekday of the month".
    assert_eq!(
        expanded("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1;COUNT=4", first, 2026, 2027),
        ["2026-10-01 09", "2026-10-30 09", "2026-11-30 09", "2026-12-31 09"]
    );
    // And "the first working day".
    assert_eq!(
        expanded("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=1;COUNT=3", first, 2026, 2027),
        ["2026-10-01 09", "2026-11-02 09", "2026-12-01 09"]
    );
    assert_eq!(
        expanded("FREQ=MONTHLY;BYMONTHDAY=13;BYDAY=FR;COUNT=3", first, 2026, 2028),
        ["2026-10-01 09", "2026-11-13 09", "2027-08-13 09"]
    );
}

#[test]
fn yearly_rules_keep_29_february_to_leap_years_and_read_month_and_year_ordinals() {
    let leap_day = wall(2024, 2, 29, 12);
    assert_eq!(
        expanded("FREQ=YEARLY;COUNT=3", leap_day, 2024, 2040),
        ["2024-02-29 12", "2028-02-29 12", "2032-02-29 12"]
    );
    let start = wall(2026, 1, 1, 10);
    assert_eq!(
        expanded("FREQ=YEARLY;BYMONTH=11;BYDAY=4TH;COUNT=3", start, 2026, 2030),
        ["2026-01-01 10", "2026-11-26 10", "2027-11-25 10"]
    );
    assert_eq!(
        expanded("FREQ=YEARLY;BYDAY=20MO;COUNT=2", start, 2026, 2030),
        ["2026-01-01 10", "2026-05-18 10"]
    );
    assert_eq!(
        expanded("FREQ=YEARLY;BYMONTHDAY=1;COUNT=3", start, 2026, 2030),
        ["2026-01-01 10", "2026-02-01 10", "2026-03-01 10"]
    );
    assert_eq!(
        expanded("FREQ=YEARLY;BYMONTH=3,10;BYDAY=-1SU;COUNT=3", start, 2026, 2030),
        ["2026-01-01 10", "2026-03-29 10", "2026-10-25 10"]
    );
}

#[test]
fn until_ends_the_rule_and_the_earlier_of_count_and_until_wins() {
    let start = wall(2026, 10, 5, 9);
    assert_eq!(
        expanded("FREQ=DAILY;UNTIL=20261007", start, 2026, 2026),
        ["2026-10-05 09", "2026-10-06 09", "2026-10-07 09"]
    );
    assert_eq!(
        expanded("FREQ=DAILY;COUNT=10;UNTIL=20261006T090000Z", start, 2026, 2026),
        ["2026-10-05 09", "2026-10-06 09"]
    );
    assert_eq!(
        expanded("FREQ=DAILY;COUNT=2;UNTIL=20261031", start, 2026, 2026),
        ["2026-10-05 09", "2026-10-06 09"]
    );
}

#[test]
fn the_jump_to_the_kept_range_finds_what_stepping_finds() {
    let start = wall(1998, 3, 2, 9);
    for text in [
        "FREQ=DAILY",
        "FREQ=DAILY;INTERVAL=3",
        "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH",
        "FREQ=MONTHLY;BYDAY=-1FR",
        "FREQ=MONTHLY;INTERVAL=5;BYMONTHDAY=31",
        "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29",
        "FREQ=YEARLY;INTERVAL=4",
    ] {
        let rule = parse_rule(text).expect("a rule");
        let jumped = starts(&rule, start, 2026, 2027);
        let stepped: Vec<String> = starts(&rule, start, 1998, 2027)
            .into_iter()
            .filter(|shown| shown.as_str() >= "2026")
            .collect();
        assert_eq!(jumped, stepped, "{text}");
    }
}

#[test]
fn a_long_count_from_1900_stays_within_the_step_cap_or_reports_it() {
    let rule = parse_rule("FREQ=DAILY;COUNT=100000").expect("a rule");
    let keep = WallRange {
        first: wall(2026, 1, 1, 0),
        last: wall(2027, 1, 1, 0),
    };
    let mut budget = Budget::new(&StoppedClock, std::time::Duration::from_secs(2));
    match expand_rule(&rule, wall(1900, 1, 1, 9), None, keep, &mut budget) {
        Expanded::Starts(starts) => assert_eq!(starts.len(), 365),
        Expanded::TooManySteps => {}
        Expanded::OutOfTime => panic!("a stopped clock never runs out"),
    }
    let endless = parse_rule("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30").expect("a rule");
    let mut budget = Budget::new(&StoppedClock, std::time::Duration::from_secs(2));
    assert_eq!(
        expand_rule(&endless, wall(1900, 1, 1, 9), None, keep, &mut budget),
        Expanded::Starts(Vec::new())
    );
}
