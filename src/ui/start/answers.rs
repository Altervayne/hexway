//! Offline answers to what is typed: arithmetic (`+ - * / ^` and brackets),
//! `N% of M`, colours (HEX, `rgb()`, `hsl()`, `hsv()` and `cmyk()` into each
//! other, in `colours`), units (`10 km in mi`, in `units`), whole numbers in another base (`255 in hex`, in `bases`), dates
//! (`days until 24 Dec`, in `dates`) and the time in
//! a place (`time in Tokyo`, in `place_times`). Evaluation runs on the UI
//! thread as the person types, so it is bounded: a capped input, one linear
//! pass, a capped nesting depth, and a capped exponent. Numbers read and show
//! in the active language's way: where the decimal mark is a comma, a comma
//! and a point both mark decimals; where it is a point, a comma only groups
//! thousands, strictly. A number or a date whose reading is not certain has
//! no answer, never a guess. Colours stay CSS in every language.

// Submodules.
mod bases;
#[cfg(test)]
mod bases_tests;
mod colours;
#[cfg(test)]
mod colours_tests;
#[cfg_attr(not(test), expect(dead_code, reason = "the converter window reads the core's lists and texts"))]
pub(in crate::ui) mod converter_core;
#[cfg(test)]
mod converter_core_tests;
mod converter_listing;
mod converter_texts;
mod date_reading;
mod dates;
#[cfg(test)]
mod dates_tests;
mod joins;
mod moment;
mod number_reading;
mod place_times;
mod unit_figures;
mod unit_names;
mod unit_table;
#[cfg(test)]
mod unit_forms_tests;
#[cfg(test)]
mod unit_table_tests;
mod units;
#[cfg(test)]
mod units_catalog_tests;
#[cfg(test)]
mod units_pins_tests;
#[cfg(test)]
mod units_tests;

// -- Crate Imports --
use crate::locale::{Catalog, TemplateKey, TextKey};
use number_reading::{Parser, read_number_prefix, whole_number_value};

pub(super) use colours::colour_answers;
pub use converter_core::Prefill;
pub(super) use units::bare_value;
pub use moment::AnswerSources;
pub(super) use moment::Moment;
#[cfg(test)]
pub(in crate::ui) use moment::utc_sources;

/// What was understood, before the answer. {expression}: the query with its
/// decimal marks as the language writes them.
const ECHO: TemplateKey<1> = TemplateKey::new("answer.echo", ["expression"]);
/// The word between a percentage and what it is a percentage of.
const PERCENT_OF: TextKey = TextKey::new("answer.percent_of");
/// English's word, understood in every language.
const PERCENT_OF_ENGLISH: &str = "of";

/// The longest query evaluated.
const MAXIMUM_LENGTH: usize = 128;

/// An answer: what was understood, the value, a colour to show beside it as
/// red, green, blue and alpha, and what the converter window opens on for it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Answer {
    pub(super) echo: String,
    pub(super) value: String,
    pub(super) swatch: Option<(u8, u8, u8, u8)>,
    /// Set for a unit, a colour and a number in a base; the others have no
    /// page in the window.
    pub(super) open_with: Option<Prefill>,
}

impl Answer {
    /// An answer with no swatch and nothing for the window to open on.
    pub(super) fn plain(echo: String, value: String) -> Answer {
        Answer {
            echo,
            value,
            swatch: None,
            open_with: None,
        }
    }
}

/// The answer to `query`, if it is a question Start can answer, in
/// `catalog`'s numbers.
pub(super) fn answer(query: &str, catalog: &Catalog) -> Option<Answer> {
    let query = query.trim();
    if query.is_empty() || query.len() > MAXIMUM_LENGTH {
        return None;
    }
    let comma_decimal = catalog.decimal() == ',';
    let shown = |value: f64| number_text(value, catalog);
    let echo = || {
        let expression = if comma_decimal {
            query.replace('.', ",")
        } else {
            query.to_owned()
        };
        catalog.fill(ECHO, [&expression])
    };
    if let Some(found) = bases::conversion(query, catalog) {
        return Some(found);
    }
    if let Some(found) = units::conversion(query, catalog) {
        return Some(found);
    }
    let value = percent_value(query, catalog, comma_decimal)
        .or_else(|| arithmetic_value(query, comma_decimal))?;
    Some(Answer::plain(echo(), shown(value)))
}

/// The answer to `query` if it asks about a date or the time in a place, at
/// `moment`. Asked before the others, so "2026-12-24" is a date, not a
/// subtraction; numbers alone are a date only after a word that asks for
/// one, so "12/10" stays a division.
pub(super) fn moment_answer(query: &str, catalog: &Catalog, moment: Moment<'_>) -> Option<Answer> {
    let query = query.trim();
    if query.is_empty() || query.len() > MAXIMUM_LENGTH {
        return None;
    }
    dates::date_answer(query, catalog, moment).or_else(|| place_times::time_answer(query, catalog, moment))
}

fn arithmetic_value(query: &str, comma_decimal: bool) -> Option<f64> {
    // A bare number is not a question.
    let has_operator = query
        .char_indices()
        .any(|(index, character)| "+*/^()".contains(character) || (character == '-' && index > 0));
    if !has_operator {
        return None;
    }
    let value = whole_number_value(query, comma_decimal, |parser: &mut Parser<'_>| {
        parser.expression()
    })?;
    value.is_finite().then_some(value)
}

/// `15% of 80`, or `15 % de 80` where the language says "de".
fn percent_value(query: &str, catalog: &Catalog, comma_decimal: bool) -> Option<f64> {
    let lower = query.to_lowercase();
    let (percent, rest) = lower.split_once('%')?;
    let rest = rest.trim_start();
    let of = [catalog.text(PERCENT_OF), PERCENT_OF_ENGLISH]
        .into_iter()
        .find_map(|word| {
            rest.strip_prefix(word)
                .filter(|after| after.starts_with(' '))
        })?;
    let number = |text: &str| {
        whole_number_value(text, comma_decimal, |parser: &mut Parser<'_>| {
            parser.number()
        })
    };
    let value = number(percent)? / 100.0 * number(of)?;
    value.is_finite().then_some(value)
}

/// `value` in `catalog`'s numbers: plainly from a millionth up to a million
/// billion, as six figures times a power of ten past that.
pub(super) fn number_text(value: f64, catalog: &Catalog) -> String {
    if value != 0.0 && !(1e-6..1e15).contains(&value.abs()) {
        return unit_figures::shown_number(value, catalog);
    }
    catalog.decimal_text(&format_number(value))
}

/// A number in the plain range as an answer shows it: whole numbers plain,
/// others to at most ten decimals with trailing zeros cut.
pub(super) fn format_number(value: f64) -> String {
    if value == value.trunc() {
        return format!("{}", value as i64);
    }
    let text = format!("{value:.10}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PERCENT_OF, answer, colour_answers, format_number};
    use crate::locale::{Catalog, PSEUDO_TAG, offered_languages};

    /// The first answer Start gives: a colour's rows, else any other answer.
    fn first(query: &str, catalog: &Catalog) -> Option<String> {
        match colour_answers(query, catalog).into_iter().next() {
            Some((found, _)) => Some(found.value),
            None => answer(query, catalog).map(|answer| answer.value),
        }
    }

    fn value(query: &str) -> Option<String> {
        first(query, Catalog::english())
    }

    fn french(query: &str) -> Option<String> {
        first(query, Catalog::bundled("fr").expect("bundled"))
    }

    #[test]
    fn english_groups_thousands_strictly_and_never_guesses_a_comma() {
        assert_eq!(value("1,000 + 1"), Some("1001".to_owned()));
        assert_eq!(value("12,345.5 * 2"), Some("24691".to_owned()));
        assert_eq!(value("1,5 + 1"), None);
        assert_eq!(value("1,0000 + 1"), None);
        assert_eq!(value("1.000,5 + 1"), None);
    }

    #[test]
    fn french_reads_both_marks_as_decimals_and_answers_with_a_comma() {
        assert_eq!(french("1,5 * 2"), Some("3".to_owned()));
        assert_eq!(french("1.5 + 1"), Some("2,5".to_owned()));
        assert_eq!(french("1,000 + 1"), Some("2".to_owned()));
        assert_eq!(french("10 / 4"), Some("2,5".to_owned()));
        assert_eq!(french("1,234,5 + 1"), None);
        assert_eq!(french("15 % de 80"), Some("12".to_owned()));
        assert_eq!(french("15% of 80"), Some("12".to_owned()));
        assert_eq!(french("rgb(242, 140, 40)"), Some("#F28C28".to_owned()));
        let catalog = Catalog::bundled("fr").expect("bundled");
        let echoed = answer("1.500 * 2", catalog).expect("an answer");
        assert_eq!(echoed.echo, "1,500 * 2 =");
    }

    #[test]
    fn colour_answers_are_the_exact_texts_hexpick_copies() {
        let orange = crate::render::theme::Rgb8::new(242, 140, 40);
        assert_eq!(value("#F28C28"), Some(orange.rgb_text()));
        assert_eq!(value("#f28c28"), Some(orange.rgb_text()), "either case in, one form out");
        assert_eq!(value(&orange.rgb_text()), Some(orange.hex_text()));
        assert_eq!(french("#F28C28"), Some(orange.rgb_text()), "code in every language");
    }

    #[test]
    fn arithmetic_follows_precedence_and_brackets() {
        assert_eq!(value("2 + 3 * 4"), Some("14".to_owned()));
        assert_eq!(value("(2 + 3) * 4"), Some("20".to_owned()));
        assert_eq!(value("2 ^ 3 ^ 2"), Some("512".to_owned()));
        assert_eq!(value("-3 + 1"), Some("-2".to_owned()));
        assert_eq!(value("10 / 4"), Some("2.5".to_owned()));
        assert_eq!(value("1 / 3"), Some("0.3333333333".to_owned()));
    }

    #[test]
    fn non_questions_and_unbounded_work_have_no_answer() {
        for query in [
            "42",
            "chrome",
            "1 / 0",
            "2 ^ 99999",
            "(1 +",
            "1 + + ",
            "",
            "3 -",
        ] {
            assert_eq!(value(query), None, "{query}");
        }
        let deep = format!("{}1{}", "(".repeat(40), ")".repeat(40));
        assert_eq!(value(&format!("{deep}+1")), None);
        assert_eq!(value(&"1+".repeat(80)), None);
    }

    #[test]
    fn the_percentage_word_is_one_lower_case_word_in_every_language() {
        for tag in offered_languages().chain([PSEUDO_TAG]) {
            let word = Catalog::bundled(tag).expect("bundled").text(PERCENT_OF);
            assert!(
                !word.is_empty() && word.chars().all(|character| character.is_lowercase()),
                "{tag}: {word:?}"
            );
        }
    }

    #[test]
    fn percentages_and_colours_answer() {
        assert_eq!(value("15% of 80"), Some("12".to_owned()));
        let (colour, _) = colour_answers("#f28c28", Catalog::english()).remove(0);
        assert_eq!(colour.value, "rgb(242, 140, 40)");
        assert_eq!(colour.swatch, Some((242, 140, 40, 255)));
        assert_eq!(value("rgb(242, 140, 40)"), Some("#F28C28".to_owned()));
        assert_eq!(format_number(0.1 + 0.2), "0.3");
    }

    #[test]
    fn random_queries_never_panic_or_answer_with_a_non_finite_number() {
        let pieces = [
            "0",
            "1",
            "9",
            ".",
            "+",
            "-",
            "*",
            "/",
            "^",
            "(",
            ")",
            " ",
            "%",
            " of ",
            "rgb(",
            ",",
            "#",
            "f",
            "e",
            "inf",
            "nan",
            "1e308",
            "255",
            "256",
            "\u{E9}",
            "99999999999",
        ];
        let mut seed = 0xDEAD_BEEF_u32;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize
        };
        let fixed = [
            "2^1023*2",
            "10^308*10",
            "-(2^1023)*4",
            "1e5% of 2",
            "99999999999999999999+1",
            "(-8)^(1/3)",
            "1..2 + 1",
        ];
        let random = (0..20_000).map(|_| {
            (0..next() % 24)
                .map(|_| pieces[next() % pieces.len()])
                .collect::<String>()
        });
        for query in fixed.iter().map(|query| (*query).to_owned()).chain(random) {
            if let Some(found) = answer(&query, Catalog::english()) {
                let shown = found.value.to_ascii_lowercase();
                assert!(
                    !shown.contains("nan") && !shown.contains("inf"),
                    "{query:?} -> {shown}"
                );
            }
        }
    }
}
