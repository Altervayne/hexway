//! The values a calendar's dates are written in: a date, a UTC date-time, a
//! date-time in a named zone, a floating one, a duration, and a zone's offset.
//! A value outside 1900 to 2200, or one that does not read, is `None`, never
//! a guess.

// -- Crate Imports --
use super::content_line::ContentLine;
use crate::calendar::civil::{CivilDate, SECONDS_PER_DAY, WallTime};

/// A date or date-time as written, with how it is to be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DateValue {
    /// A calendar day, the same in every zone.
    Date(CivilDate),
    /// An instant, in seconds since 1970 UTC.
    Utc(i64),
    /// A wall time in the zone a `TZID` names.
    Zoned { wall: i64, zone: String },
    /// A wall time wherever the viewer is.
    Floating(i64),
}

impl DateValue {
    pub fn is_date(&self) -> bool {
        matches!(self, DateValue::Date(_))
    }
}

/// `YYYYMMDD`.
pub fn parse_date(text: &str) -> Option<CivilDate> {
    if text.len() != 8 || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let year = text[..4].parse().ok()?;
    let month = text[4..6].parse().ok()?;
    let day = text[6..].parse().ok()?;
    CivilDate::new(year, month, day)
}

/// `YYYYMMDDTHHMMSS`, with `Z` after it when UTC. A leap second reads as the
/// second before it.
pub fn parse_date_time(text: &str) -> Option<(WallTime, bool)> {
    let (text, utc) = match text.strip_suffix(['Z', 'z']) {
        Some(rest) => (rest, true),
        None => (text, false),
    };
    let (date, time) = text.split_once(['T', 't'])?;
    if time.len() != 6 || !time.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let date = parse_date(date)?;
    let hour: u32 = time[..2].parse().ok()?;
    let minute: u32 = time[2..4].parse().ok()?;
    let second: u32 = time[4..].parse().ok()?;
    if hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let second = hour * 3600 + minute * 60 + second.min(59);
    Some((WallTime { date, second }, utc))
}

/// One date or date-time of `line`'s value, read by its `VALUE` and `TZID`.
pub fn parse_date_value(line: &ContentLine, text: &str) -> Option<DateValue> {
    let text = text.trim();
    let date_only = line
        .param("VALUE")
        .is_some_and(|value| value.eq_ignore_ascii_case("DATE"))
        || (text.len() == 8 && !text.contains(['T', 't']));
    if date_only {
        return parse_date(text).map(DateValue::Date);
    }
    let (wall, utc) = parse_date_time(text)?;
    let wall = wall.wall_seconds();
    Some(match (utc, line.param("TZID")) {
        (true, _) => DateValue::Utc(wall),
        (false, Some(zone)) if !zone.trim().is_empty() => DateValue::Zoned {
            wall,
            zone: zone.trim().to_owned(),
        },
        (false, _) => DateValue::Floating(wall),
    })
}

/// A duration in seconds: `P1W`, `P2DT3H`, `PT90M`, with an optional sign.
pub fn parse_duration(text: &str) -> Option<i64> {
    let text = text.trim();
    let (negative, text) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let mut rest = text.strip_prefix(['P', 'p'])?;
    let mut seconds: i64 = 0;
    let mut in_time = false;
    let mut any = false;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix(['T', 't']) {
            in_time = true;
            rest = after;
            continue;
        }
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 || digits > 9 {
            return None;
        }
        let number: i64 = rest[..digits].parse().ok()?;
        let unit = rest[digits..].chars().next()?.to_ascii_uppercase();
        let scale = match (unit, in_time) {
            ('W', false) => 7 * SECONDS_PER_DAY,
            ('D', false) => SECONDS_PER_DAY,
            ('H', true) => 3600,
            ('M', true) => 60,
            ('S', true) => 1,
            _ => return None,
        };
        seconds = seconds.checked_add(number.checked_mul(scale)?)?;
        rest = &rest[digits + 1..];
        any = true;
    }
    any.then_some(if negative { -seconds } else { seconds })
}

/// A zone offset: `+HHMM` or `-HHMMSS`, in seconds east of UTC.
pub fn parse_offset(text: &str) -> Option<i32> {
    let text = text.trim();
    let sign = match text.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits = &text[1..];
    if !(digits.len() == 4 || digits.len() == 6) || !digits.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let hours: i32 = digits[..2].parse().ok()?;
    let minutes: i32 = digits[2..4].parse().ok()?;
    let seconds: i32 = if digits.len() == 6 {
        digits[4..].parse().ok()?
    } else {
        0
    };
    if hours > 23 || minutes > 59 || seconds > 59 {
        return None;
    }
    Some(sign * (hours * 3600 + minutes * 60 + seconds))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DateValue, parse_date, parse_date_time, parse_date_value, parse_duration, parse_offset};
    use crate::calendar::civil::{CivilDate, WallTime};
    use crate::calendar::ics::content_line::parse_content_line;

    fn value(line: &str) -> Option<DateValue> {
        let line = parse_content_line(line).expect("a property");
        let text = line.value.clone();
        parse_date_value(&line, &text)
    }

    #[test]
    fn the_four_kinds_of_date_read_by_their_parameters() {
        let date = CivilDate::new(2026, 10, 5).expect("a date");
        let ten = WallTime {
            date,
            second: 36_000,
        }
        .wall_seconds();
        assert_eq!(value("DTSTART;VALUE=DATE:20261005"), Some(DateValue::Date(date)));
        assert_eq!(value("DTSTART:20261005"), Some(DateValue::Date(date)));
        assert_eq!(value("DTSTART:20261005T100000Z"), Some(DateValue::Utc(ten)));
        assert_eq!(
            value("DTSTART;TZID=Europe/Paris:20261005T100000"),
            Some(DateValue::Zoned {
                wall: ten,
                zone: "Europe/Paris".to_owned()
            })
        );
        assert_eq!(value("DTSTART:20261005T100000"), Some(DateValue::Floating(ten)));
        assert_eq!(value("DTSTART;VALUE=DATE:20261005T100000"), None);
    }

    #[test]
    fn out_of_range_and_broken_dates_do_not_read() {
        assert!(parse_date("00000101").is_none());
        assert!(parse_date("99991231").is_none());
        assert!(parse_date("2026023").is_none());
        assert!(parse_date("20260230").is_none());
        assert!(parse_date_time("20261005T250000").is_none());
        assert!(parse_date_time("20261005T1000").is_none());
        assert!(parse_date_time("20261005").is_none());
        let (leap, utc) = parse_date_time("20261231T235960Z").expect("reads");
        assert!(utc && leap.second == 86_399);
    }

    #[test]
    fn durations_and_offsets_read_in_seconds() {
        assert_eq!(parse_duration("P1D"), Some(86_400));
        assert_eq!(parse_duration("PT1H30M"), Some(5400));
        assert_eq!(parse_duration("P1W"), Some(604_800));
        assert_eq!(parse_duration("-PT15M"), Some(-900));
        assert_eq!(parse_duration("P2DT1S"), Some(172_801));
        assert_eq!(parse_duration("P"), None);
        assert_eq!(parse_duration("PT1D"), None);
        assert_eq!(parse_duration("P9999999999D"), None);
        assert_eq!(parse_offset("+0200"), Some(7200));
        assert_eq!(parse_offset("-0530"), Some(-19_800));
        assert_eq!(parse_offset("+013015"), Some(5415));
        assert_eq!(parse_offset("0200"), None);
        assert_eq!(parse_offset("+2500"), None);
    }
}
