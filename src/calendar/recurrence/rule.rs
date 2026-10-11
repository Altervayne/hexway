//! An `RRULE` read into the subset Hexway expands: `FREQ` from `DAILY` to
//! `YEARLY`, `INTERVAL`, `COUNT`, `UNTIL`, `BYDAY` with ordinals, `BYMONTHDAY`,
//! `BYMONTH`, `BYSETPOS` and `WKST`. A rule using anything else is
//! unsupported; one breaking the grammar or its ranges is malformed. Either
//! way the event shows its first instance only, never an extrapolation.

// -- Crate Imports --
use crate::calendar::civil::Weekday;

/// How often a rule repeats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frequency {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

/// One `BYDAY` entry: a weekday, with an ordinal such as the `-1` of "the
/// last Friday".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DayEntry {
    pub ordinal: Option<i8>,
    pub weekday: Weekday,
}

/// How a rule ends, as written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleEnd {
    /// A date: the rule runs through that whole day.
    Date(i64),
    /// A date-time in UTC, as seconds since 1970.
    Utc(i64),
    /// A date-time with no zone, in the event's own wall time.
    Wall(i64),
}

/// A rule within the subset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecurrenceRule {
    pub frequency: Frequency,
    pub interval: u32,
    pub count: Option<u32>,
    pub until: Option<RuleEnd>,
    pub by_day: Vec<DayEntry>,
    pub by_month_day: Vec<i8>,
    pub by_month: Vec<u8>,
    pub by_set_pos: Vec<i16>,
    pub week_start: Weekday,
}

/// Why a rule is not expanded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleProblem {
    Unsupported,
    Malformed,
}

const MAXIMUM_INTERVAL: u32 = 1000;
pub const MAXIMUM_COUNT: u32 = 100_000;

fn weekday_of(text: &str) -> Option<Weekday> {
    Some(match text.to_ascii_uppercase().as_str() {
        "MO" => Weekday::Monday,
        "TU" => Weekday::Tuesday,
        "WE" => Weekday::Wednesday,
        "TH" => Weekday::Thursday,
        "FR" => Weekday::Friday,
        "SA" => Weekday::Saturday,
        "SU" => Weekday::Sunday,
        _ => return None,
    })
}

/// Each item of a comma list read by `read`, or `None` when one fails.
fn list<T>(value: &str, read: impl Fn(&str) -> Option<T>) -> Option<Vec<T>> {
    value.split(',').map(|item| read(item.trim())).collect()
}

/// A signed whole number within `low..=high`, not zero.
fn signed(text: &str, low: i32, high: i32) -> Option<i32> {
    let number: i32 = text.strip_prefix('+').unwrap_or(text).parse().ok()?;
    ((low..=high).contains(&number) && number != 0).then_some(number)
}

/// Read a rule's text.
pub fn parse_rule(text: &str) -> Result<RecurrenceRule, RuleProblem> {
    use RuleProblem::{Malformed, Unsupported};
    let mut frequency = None;
    let mut rule = RecurrenceRule {
        frequency: Frequency::Daily,
        interval: 1,
        count: None,
        until: None,
        by_day: Vec::new(),
        by_month_day: Vec::new(),
        by_month: Vec::new(),
        by_set_pos: Vec::new(),
        week_start: Weekday::Monday,
    };
    let mut seen: Vec<String> = Vec::new();
    for part in text.trim().split(';').filter(|part| !part.trim().is_empty()) {
        let (name, value) = part.split_once('=').ok_or(Malformed)?;
        let name = name.trim().to_ascii_uppercase();
        let value = value.trim();
        if seen.contains(&name) {
            return Err(Malformed);
        }
        seen.push(name.clone());
        match name.as_str() {
            "FREQ" => {
                frequency = Some(match value.to_ascii_uppercase().as_str() {
                    "DAILY" => Frequency::Daily,
                    "WEEKLY" => Frequency::Weekly,
                    "MONTHLY" => Frequency::Monthly,
                    "YEARLY" => Frequency::Yearly,
                    "SECONDLY" | "MINUTELY" | "HOURLY" => return Err(Unsupported),
                    _ => return Err(Malformed),
                });
            }
            "INTERVAL" => {
                rule.interval = value.parse().map_err(|_| Malformed)?;
                if !(1..=MAXIMUM_INTERVAL).contains(&rule.interval) {
                    return Err(Malformed);
                }
            }
            "COUNT" => {
                let count: u32 = value.parse().map_err(|_| Malformed)?;
                if !(1..=MAXIMUM_COUNT).contains(&count) {
                    return Err(Malformed);
                }
                rule.count = Some(count);
            }
            "UNTIL" => rule.until = Some(rule_end(value).ok_or(Malformed)?),
            "BYDAY" => {
                rule.by_day = list(value, |item| {
                    let split = item.len().checked_sub(2)?;
                    let weekday = weekday_of(item.get(split..)?)?;
                    let ordinal = match &item[..split] {
                        "" => None,
                        number => Some(signed(number, -53, 53)? as i8),
                    };
                    Some(DayEntry { ordinal, weekday })
                })
                .ok_or(Malformed)?;
            }
            "BYMONTHDAY" => {
                rule.by_month_day = list(value, |item| Some(signed(item, -31, 31)? as i8))
                    .ok_or(Malformed)?;
            }
            "BYMONTH" => {
                rule.by_month = list(value, |item| {
                    let month: u8 = item.parse().ok()?;
                    (1..=12).contains(&month).then_some(month)
                })
                .ok_or(Malformed)?;
            }
            "BYSETPOS" => {
                rule.by_set_pos = list(value, |item| Some(signed(item, -366, 366)? as i16))
                    .ok_or(Malformed)?;
            }
            "WKST" => rule.week_start = weekday_of(value).ok_or(Malformed)?,
            _ => return Err(Unsupported),
        }
    }
    rule.frequency = frequency.ok_or(Malformed)?;
    let ordinals = rule.by_day.iter().any(|entry| entry.ordinal.is_some());
    let ordinal_room = match rule.frequency {
        Frequency::Daily | Frequency::Weekly => 0,
        Frequency::Monthly => 5,
        Frequency::Yearly => 53,
    };
    let out_of_room = rule
        .by_day
        .iter()
        .any(|entry| entry.ordinal.is_some_and(|ordinal| ordinal.unsigned_abs() > ordinal_room));
    if (ordinals && ordinal_room == 0) || out_of_room {
        return Err(Malformed);
    }
    Ok(rule)
}

/// An `UNTIL` value.
fn rule_end(value: &str) -> Option<RuleEnd> {
    use crate::calendar::ics::{parse_date, parse_date_time};
    if let Some(date) = parse_date(value) {
        return Some(RuleEnd::Date(date.day_number()));
    }
    let (wall, utc) = parse_date_time(value)?;
    let seconds = wall.wall_seconds();
    Some(if utc {
        RuleEnd::Utc(seconds)
    } else {
        RuleEnd::Wall(seconds)
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DayEntry, Frequency, RuleEnd, RuleProblem, parse_rule};
    use crate::calendar::civil::{CivilDate, Weekday};

    #[test]
    fn the_subset_reads_with_its_ordinals_and_set_positions() {
        let rule = parse_rule("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1;INTERVAL=2")
            .expect("a rule");
        assert_eq!(rule.frequency, Frequency::Monthly);
        assert_eq!(rule.interval, 2);
        assert_eq!(rule.by_day.len(), 5);
        assert_eq!(rule.by_set_pos, [-1]);
        let last_friday = parse_rule("freq=yearly;byday=-1FR;bymonth=10").expect("a rule");
        assert_eq!(
            last_friday.by_day,
            [DayEntry {
                ordinal: Some(-1),
                weekday: Weekday::Friday
            }]
        );
        let until = parse_rule("FREQ=WEEKLY;UNTIL=20261231;WKST=SU").expect("a rule");
        let day = CivilDate::new(2026, 12, 31).expect("a date").day_number();
        assert_eq!(until.until, Some(RuleEnd::Date(day)));
        assert_eq!(until.week_start, Weekday::Sunday);
        assert!(matches!(
            parse_rule("FREQ=DAILY;UNTIL=20261231T120000Z").expect("a rule").until,
            Some(RuleEnd::Utc(_))
        ));
    }

    #[test]
    fn rules_outside_the_subset_or_the_grammar_are_refused() {
        let problem = |text| parse_rule(text).expect_err("refused");
        assert_eq!(problem("FREQ=HOURLY"), RuleProblem::Unsupported);
        assert_eq!(problem("FREQ=SECONDLY"), RuleProblem::Unsupported);
        assert_eq!(problem("FREQ=YEARLY;BYWEEKNO=20"), RuleProblem::Unsupported);
        assert_eq!(problem("FREQ=DAILY;INTERVAL=0"), RuleProblem::Malformed);
        assert_eq!(problem("FREQ=MONTHLY;BYMONTHDAY=0"), RuleProblem::Malformed);
        assert_eq!(problem("FREQ=MONTHLY;BYSETPOS=0;BYDAY=MO"), RuleProblem::Malformed);
        assert_eq!(problem("FREQ=MONTHLY;BYDAY=6MO"), RuleProblem::Malformed);
        assert_eq!(problem("FREQ=WEEKLY;BYDAY=1MO"), RuleProblem::Malformed);
        assert_eq!(problem("FREQ=DAILY;COUNT=100001"), RuleProblem::Malformed);
        assert_eq!(problem("FREQ=DAILY;FREQ=WEEKLY"), RuleProblem::Malformed);
        assert_eq!(problem("INTERVAL=2"), RuleProblem::Malformed);
        assert_eq!(problem("FREQ=DAILY;BYDAY=XX"), RuleProblem::Malformed);
        assert_eq!(problem("FREQ=DAILY;UNTIL=99991231"), RuleProblem::Malformed);
        assert_eq!(problem("FREQ=DAILY;COUNT"), RuleProblem::Malformed);
        assert_eq!(problem("FREQ=DAILY;BYDAY=\u{e9}"), RuleProblem::Malformed);
    }
}
