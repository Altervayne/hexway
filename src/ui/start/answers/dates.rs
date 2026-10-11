//! Date answers: "days until 24 Dec" (the count, the date it reached),
//! "in 90 days" (the date), "week 42" (its first and last days) and "week"
//! (this week's number), both counted as the regional format counts weeks,
//! and a date's weekday ("1 Jan 2027"). Years and week numbers are filled as
//! plain digits, never grouped like counts.

// -- Crate Imports --
use super::Answer;
use super::date_reading::{month_names, read_date};
use super::moment::{Moment, after_phrase, phrases};
use crate::calendar::CivilDate;
use crate::locale::{Catalog, PluralKey, TemplateKey, TextKey, folded_text};
use crate::ui::widgets::{DAY, MONTHS, MONTHS_SHORT, WEEKDAYS, WEEKDAYS_SHORT};

/// The words that ask how many days until a date, as in "days until 24 Dec".
const UNTIL_WORDS: TextKey = TextKey::new("answer.until_words");
/// The word before a count ahead, as in "in 90 days".
const IN_WORD: TextKey = TextKey::new("answer.in_word");
const DAY_WORDS: TextKey = TextKey::new("answer.day_words");
const WEEK_WORDS: TextKey = TextKey::new("answer.week_words");
/// The words that ask which week it is.
const THIS_WEEK_WORDS: TextKey = TextKey::new("answer.this_week_words");

const DATE: TemplateKey<4> =
    TemplateKey::new("answer.date", ["weekday_short", "day", "month_short", "year"]);
const DAY_MONTH: TemplateKey<3> =
    TemplateKey::new("answer.day_month", ["weekday_short", "day", "month_short"]);
const DATE_LONG: TemplateKey<3> = TemplateKey::new("answer.date_long", ["day", "month", "year"]);
const DAYS: PluralKey<0> = PluralKey::new("answer.days", []);
const DAYS_AGO: PluralKey<0> = PluralKey::new("answer.days_ago", []);
const DAYS_UNTIL_ECHO: TemplateKey<1> = TemplateKey::new("answer.days_until_echo", ["date"]);
const IN_DAYS_ECHO: PluralKey<0> = PluralKey::new("answer.in_days_echo", []);
const IN_WEEKS_ECHO: PluralKey<0> = PluralKey::new("answer.in_weeks_echo", []);
const WEEK_SPAN: TemplateKey<2> = TemplateKey::new("answer.week_span", ["first", "last"]);
const WEEK_ECHO: TemplateKey<1> = TemplateKey::new("answer.week_echo", ["number"]);
const WEEK: TemplateKey<1> = TemplateKey::new("answer.week", ["number"]);
const THIS_WEEK_ECHO: TextKey = TextKey::new("answer.this_week_echo");
const DATE_ECHO: TemplateKey<1> = TemplateKey::new("answer.date_echo", ["date"]);

/// The furthest ahead "in N days" reaches.
const MAXIMUM_DAYS_AHEAD: i64 = 36_525;

/// The answer to `query` if it asks about a date.
pub(super) fn date_answer(query: &str, catalog: &Catalog, moment: Moment<'_>) -> Option<Answer> {
    let folded = folded_text(query.trim());
    // Reading the local zone costs a call into Windows, so it waits for a
    // query that reads as a date question.
    let today = || moment.today();
    let months = month_names(catalog);
    let order = moment.sources.region.date_order;
    let echoed = |echo: String, value: String| {
        Some(Answer {
            echo,
            value,
            swatch: None,
        })
    };
    if let Some(rest) = after_phrase(&folded, &phrases(catalog, UNTIL_WORDS)) {
        let written = read_date(rest, &months, order, true)?;
        let today = today()?;
        let date = written.on_or_after(today)?;
        let days = date.day_number() - today.day_number();
        let value = if days < 0 {
            catalog.count(DAYS_AGO, days.unsigned_abs() as usize, [])
        } else {
            catalog.count(DAYS, days as usize, [])
        };
        return echoed(catalog.fill(DAYS_UNTIL_ECHO, [&date_text(catalog, date)]), value);
    }
    if let Some((count, unit, echo)) = ahead(&folded, catalog) {
        let date = today()?.add_days(i64::from(count) * unit)?;
        return echoed(catalog.count(echo, count as usize, []), date_text(catalog, date));
    }
    let weeks = moment.sources.region.weeks;
    if let Some(rest) = after_phrase(&folded, &phrases(catalog, WEEK_WORDS)) {
        let mut parts = rest.split_whitespace();
        let number: u8 = parts.next()?.parse().ok()?;
        let year = match parts.next() {
            Some(year) => year.parse().ok()?,
            None => weeks.week_of(today()?).year,
        };
        if parts.next().is_some() {
            return None;
        }
        let first = weeks.start_of_week(year, number)?;
        let last = first.add_days(6)?;
        let span = catalog.fill(
            WEEK_SPAN,
            [&day_month_text(catalog, first), &date_text(catalog, last)],
        );
        return echoed(catalog.fill(WEEK_ECHO, [&number.to_string()]), span);
    }
    if phrases(catalog, THIS_WEEK_WORDS).contains(&folded) {
        let number = weeks.week_of(today()?).week.to_string();
        return echoed(catalog.text(THIS_WEEK_ECHO).to_owned(), catalog.fill(WEEK, [&number]));
    }
    let date = read_date(&folded, &months, order, false)?.on_or_after(today()?)?;
    let echo = catalog.fill(DATE_ECHO, [&long_date_text(catalog, date)]);
    echoed(echo, catalog.text(WEEKDAYS[sunday_first(date)]).to_owned())
}

/// "in 90 days" or "in 3 weeks": the count, the days in its unit, and the
/// echo that names it.
fn ahead(folded: &str, catalog: &Catalog) -> Option<(u32, i64, PluralKey<0>)> {
    let rest = after_phrase(folded, &phrases(catalog, IN_WORD))?;
    let (number, unit) = rest.split_once(' ')?;
    let count: u32 = number.parse().ok()?;
    let unit = unit.trim();
    let (days, echo) = if phrases(catalog, DAY_WORDS).iter().any(|word| word == unit) {
        (1, IN_DAYS_ECHO)
    } else if phrases(catalog, WEEK_WORDS).iter().any(|word| word == unit) {
        (7, IN_WEEKS_ECHO)
    } else {
        return None;
    };
    (i64::from(count) * days <= MAXIMUM_DAYS_AHEAD).then_some((count, days, echo))
}

/// The index of `date`'s weekday in the clock's Sunday-first names.
fn sunday_first(date: CivilDate) -> usize {
    (usize::from(date.weekday().index()) + 1) % 7
}

/// "Thu 24 Dec 2026", as the language writes it.
pub(super) fn date_text(catalog: &Catalog, date: CivilDate) -> String {
    let month = usize::from(date.month - 1);
    catalog.fill(
        DATE,
        [
            catalog.text(WEEKDAYS_SHORT[sunday_first(date)]),
            &catalog.count(DAY, usize::from(date.day), []),
            catalog.text(MONTHS_SHORT[month]),
            &date.year.to_string(),
        ],
    )
}

/// "Mon 12 Oct": a date with no year.
fn day_month_text(catalog: &Catalog, date: CivilDate) -> String {
    let month = usize::from(date.month - 1);
    catalog.fill(
        DAY_MONTH,
        [
            catalog.text(WEEKDAYS_SHORT[sunday_first(date)]),
            &catalog.count(DAY, usize::from(date.day), []),
            catalog.text(MONTHS_SHORT[month]),
        ],
    )
}

/// "1 January 2027", in full.
fn long_date_text(catalog: &Catalog, date: CivilDate) -> String {
    catalog.fill(
        DATE_LONG,
        [
            &catalog.count(DAY, usize::from(date.day), []),
            catalog.text(MONTHS[usize::from(date.month - 1)]),
            &date.year.to_string(),
        ],
    )
}
