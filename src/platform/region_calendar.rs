//! How the person's regional format writes dates and counts weeks: the day a
//! week starts on, the rule for a year's first week, and the order of a short
//! date, read from Windows' regional format (Settings > Time and language >
//! Language and region), deliberately not from Hexway's language. A part that
//! does not read is ISO 8601's, with the day before the month.

// -- Windows Imports --
use windows::Win32::Globalization::{
    GetLocaleInfoEx, LOCALE_IFIRSTDAYOFWEEK, LOCALE_IFIRSTWEEKOFYEAR, LOCALE_RETURN_NUMBER,
    LOCALE_SSHORTDATE,
};
use windows::core::PCWSTR;

// -- Crate Imports --
use crate::calendar::{DateOrder, FirstWeek, RegionalFormat, WeekRule, Weekday};

/// One numeric value of the user's regional format.
fn regional_number(kind: u32) -> Option<u32> {
    let mut value = [0u16; 2];
    // SAFETY: a null name is the user's default locale; a numeric answer
    // fills exactly the two units handed over.
    let written =
        unsafe { GetLocaleInfoEx(PCWSTR::null(), kind | LOCALE_RETURN_NUMBER, Some(&mut value)) };
    (written == 2).then(|| u32::from(value[0]) | (u32::from(value[1]) << 16))
}

/// The user's short-date pattern, such as `dd/MM/yyyy`.
fn short_date_pattern() -> Option<String> {
    let mut pattern = [0u16; 80];
    // SAFETY: a null name is the user's default locale; the answer is cut to
    // the buffer handed over and counts its terminator.
    let written = unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_SSHORTDATE, Some(&mut pattern)) };
    let length = usize::try_from(written).ok()?.checked_sub(1)?;
    Some(String::from_utf16_lossy(pattern.get(..length)?))
}

/// The regional format, its fallback where a part does not read.
pub fn regional_format() -> RegionalFormat {
    let fallback = RegionalFormat::FALLBACK;
    let first_day = regional_number(LOCALE_IFIRSTDAYOFWEEK)
        .filter(|day| *day <= 6)
        .map_or(fallback.weeks.first_day, |day| Weekday::from_index(i64::from(day)));
    let first_week = regional_number(LOCALE_IFIRSTWEEKOFYEAR)
        .and_then(FirstWeek::from_windows)
        .unwrap_or(fallback.weeks.first_week);
    let date_order = short_date_pattern()
        .and_then(|pattern| DateOrder::of_pattern(&pattern))
        .unwrap_or(fallback.date_order);
    RegionalFormat {
        weeks: WeekRule {
            first_day,
            first_week,
        },
        date_order,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LOCALE_IFIRSTDAYOFWEEK, LOCALE_IFIRSTWEEKOFYEAR, regional_number, short_date_pattern};
    use crate::calendar::DateOrder;

    #[test]
    fn the_regional_format_answers_a_day_a_rule_and_a_date_order() {
        assert!(regional_number(LOCALE_IFIRSTDAYOFWEEK).is_some_and(|day| day <= 6));
        assert!(regional_number(LOCALE_IFIRSTWEEKOFYEAR).is_some_and(|rule| rule <= 2));
        let pattern = short_date_pattern().expect("a short-date pattern");
        assert!(DateOrder::of_pattern(&pattern).is_some(), "{pattern}");
    }
}
