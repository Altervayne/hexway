//! A date as a person types it: "24 dec", "December 24, 2026", "1er janvier
//! 2027", "2026-12-24", and after a question word "24/12" in the order the
//! regional format writes short dates. Month names come from the catalog,
//! full and short, with English's always understood. A date that cannot be
//! decided is no date, never a guess.

// -- Crate Imports --
use crate::calendar::{CivilDate, DateOrder};
use crate::locale::{Catalog, folded_text};
use crate::ui::widgets::{MONTHS, MONTHS_SHORT};

/// The years ahead a date with no year is looked for in, so 29 February
/// finds its next leap year.
const YEARS_AHEAD: i32 = 8;

/// A date as written: its day and month, and its year when given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct WrittenDate {
    pub(super) day: u8,
    pub(super) month: u8,
    pub(super) year: Option<i32>,
}

impl WrittenDate {
    /// The date it names: its own year, or with none the first time it
    /// comes on or after `today`.
    pub(super) fn on_or_after(self, today: CivilDate) -> Option<CivilDate> {
        match self.year {
            Some(year) => CivilDate::new(year, self.month, self.day),
            None => (today.year..=today.year + YEARS_AHEAD)
                .filter_map(|year| CivilDate::new(year, self.month, self.day))
                .find(|date| *date >= today),
        }
    }
}

/// Every month name a language and English give, folded, with its month.
pub(super) fn month_names(catalog: &Catalog) -> Vec<(String, u8)> {
    let mut names = Vec::new();
    for language in [catalog, Catalog::english()] {
        for (index, keys) in MONTHS.iter().zip(MONTHS_SHORT.iter()).enumerate() {
            for key in [keys.0, keys.1] {
                let name = folded_text(language.text(*key));
                names.push((name.trim_end_matches('.').to_owned(), index as u8 + 1));
            }
        }
    }
    names
}

/// A day number: digits, with an ordinal ending ("1st", "2nd", "1er").
fn day_of(token: &str) -> Option<u8> {
    let digits = token.trim_end_matches(|character: char| character.is_ascii_alphabetic());
    let ending = &token[digits.len()..];
    let known = ["", "st", "nd", "rd", "th", "er", "e"].contains(&ending);
    let day: u8 = digits.parse().ok()?;
    (known && (1..=31).contains(&day)).then_some(day)
}

fn year_of(token: &str) -> Option<i32> {
    (token.len() == 4 && token.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| token.parse().ok())
        .flatten()
}

/// The date `text` (folded) names. Numbers alone, as in "24/12", are read
/// only when `numbers_alone` is set, in `order`; an ISO date always is.
pub(super) fn read_date(
    text: &str,
    months: &[(String, u8)],
    order: DateOrder,
    numbers_alone: bool,
) -> Option<WrittenDate> {
    let text = text.replace(',', " ");
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if let [single] = tokens[..] {
        return numeric_date(single, order, numbers_alone);
    }
    let month = |token: &str| {
        let token = token.trim_end_matches('.');
        months.iter().find(|(name, _)| name == token).map(|(_, month)| *month)
    };
    let (day, month, rest) = match tokens[..] {
        [first, second, ref rest @ ..] => match (day_of(first), month(second)) {
            (Some(day), Some(month)) => (day, month, rest),
            _ => (day_of(second)?, month(first)?, rest),
        },
        _ => return None,
    };
    let year = match rest {
        [] => None,
        [year] => Some(year_of(year)?),
        _ => return None,
    };
    Some(WrittenDate { day, month, year })
}

/// "2026-12-24", or with `numbers_alone` "24/12" and "24.12.2026".
fn numeric_date(token: &str, order: DateOrder, numbers_alone: bool) -> Option<WrittenDate> {
    let parts: Vec<&str> = token.split(['-', '/', '.']).collect();
    let numbers: Vec<u32> = parts.iter().map(|part| part.parse().ok()).collect::<Option<_>>()?;
    let iso = token.contains('-') && parts.len() == 3 && parts[0].len() == 4;
    if !iso && !numbers_alone {
        return None;
    }
    let small = |value: u32| u8::try_from(value).ok();
    let (day, month, year) = match (numbers.as_slice(), iso, order) {
        (&[year, month, day], true, _) | (&[year, month, day], false, DateOrder::YearMonthDay) => {
            (day, month, Some(year))
        }
        (&[day, month, year], false, DateOrder::DayMonthYear) => (day, month, Some(year)),
        (&[month, day, year], false, DateOrder::MonthDayYear) => (day, month, Some(year)),
        (&[day, month], false, DateOrder::DayMonthYear) => (day, month, None),
        (&[month, day], false, _) => (day, month, None),
        _ => return None,
    };
    let year = match year {
        Some(year) if year >= 1000 => Some(i32::try_from(year).ok()?),
        Some(_) => return None,
        None => None,
    };
    Some(WrittenDate {
        day: small(day)?,
        month: small(month)?,
        year,
    })
}
