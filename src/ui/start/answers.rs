//! Offline answers to what is typed: arithmetic (`+ - * / ^` and brackets),
//! `N% of M`, and colours (`#RRGGBB` to `rgb(...)` and back). Evaluation runs
//! on the UI thread as the person types, so it is bounded: a capped input, one
//! linear pass, a capped nesting depth, and a capped exponent. Numbers read
//! and show in the active language's way: where the decimal mark is a comma,
//! a comma and a point both mark decimals; where it is a point, a comma only
//! groups thousands, strictly. A number whose reading is not certain has no
//! answer, never a guess. Colours stay CSS in every language.

// -- Crate Imports --
use crate::locale::{Catalog, TemplateKey, TextKey};

/// What was understood, before the answer. {expression}: the query with its
/// decimal marks as the language writes them.
const ECHO: TemplateKey<1> = TemplateKey::new("answer.echo", ["expression"]);
/// The word between a percentage and what it is a percentage of.
const PERCENT_OF: TextKey = TextKey::new("answer.percent_of");
/// English's word, understood in every language.
const PERCENT_OF_ENGLISH: &str = "of";

/// The longest query evaluated, and the deepest bracket nesting.
const MAXIMUM_LENGTH: usize = 128;
const MAXIMUM_DEPTH: usize = 32;
const MAXIMUM_EXPONENT: f64 = 1024.0;

/// An answer: what was understood, the value, and a colour to show beside it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Answer {
    pub(super) echo: String,
    pub(super) value: String,
    pub(super) swatch: Option<(u8, u8, u8)>,
}

/// The answer to `query`, if it is a question Start can answer, in
/// `catalog`'s numbers.
pub(super) fn answer(query: &str, catalog: &Catalog) -> Option<Answer> {
    let query = query.trim();
    if query.is_empty() || query.len() > MAXIMUM_LENGTH {
        return None;
    }
    let comma_decimal = catalog.decimal() == ',';
    let shown = |value: f64| catalog.decimal_text(&format_number(value));
    let echo = || {
        let expression = if comma_decimal {
            query.replace('.', ",")
        } else {
            query.to_owned()
        };
        catalog.fill(ECHO, [&expression])
    };
    if let Some(found) = colour_answer(query) {
        return Some(found);
    }
    let value = percent_value(query, catalog, comma_decimal)
        .or_else(|| arithmetic_value(query, comma_decimal))?;
    Some(Answer {
        echo: echo(),
        value: shown(value),
        swatch: None,
    })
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

/// `read` over the whole of `text`, which must leave nothing unread.
fn whole_number_value(
    text: &str,
    comma_decimal: bool,
    read: fn(&mut Parser<'_>) -> Option<f64>,
) -> Option<f64> {
    let mut parser = Parser {
        text: text.as_bytes(),
        position: 0,
        depth: 0,
        comma_decimal,
    };
    let value = read(&mut parser)?;
    parser.skip_spaces();
    (parser.position == parser.text.len()).then_some(value)
}

/// `#RRGGBB` gives `rgb(r, g, b)`; `rgb(r, g, b)` gives `#RRGGBB`.
fn colour_answer(query: &str) -> Option<Answer> {
    let hex = query
        .strip_prefix('#')
        .filter(|digits| digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit()));
    if let Some(digits) = hex {
        let channel = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
        let (red, green, blue) = (channel(0)?, channel(2)?, channel(4)?);
        return Some(Answer {
            echo: query.to_ascii_uppercase(),
            value: format!("rgb({red}, {green}, {blue})"),
            swatch: Some((red, green, blue)),
        });
    }
    let inner = query
        .to_ascii_lowercase()
        .strip_prefix("rgb(")?
        .strip_suffix(')')?
        .to_owned();
    let channels: Vec<u8> = inner
        .split(',')
        .map(|part| part.trim().parse::<u8>().ok())
        .collect::<Option<_>>()?;
    let [red, green, blue] = channels[..] else {
        return None;
    };
    Some(Answer {
        echo: query.to_owned(),
        value: format!("#{red:02X}{green:02X}{blue:02X}"),
        swatch: Some((red, green, blue)),
    })
}

/// A number as an answer shows it: whole numbers plain, others to at most ten
/// significant decimals with trailing zeros cut.
pub(super) fn format_number(value: f64) -> String {
    if value == value.trunc() && value.abs() < 1e15 {
        return format!("{}", value as i64);
    }
    if value.abs() >= 1e15 || value.abs() < 1e-6 {
        return format!("{value:e}");
    }
    let text = format!("{value:.10}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

// ##########
// # Parser #
// ##########

/// A recursive-descent parser over ASCII arithmetic.
struct Parser<'a> {
    text: &'a [u8],
    position: usize,
    depth: usize,
    /// A comma marks decimals, as a point does; otherwise it groups thousands.
    comma_decimal: bool,
}

impl Parser<'_> {
    fn skip_spaces(&mut self) {
        while self.text.get(self.position) == Some(&b' ') {
            self.position += 1;
        }
    }

    fn take(&mut self, byte: u8) -> bool {
        self.skip_spaces();
        let found = self.text.get(self.position) == Some(&byte);
        if found {
            self.position += 1;
        }
        found
    }

    /// `term (('+' | '-') term)*`
    fn expression(&mut self) -> Option<f64> {
        let mut value = self.term()?;
        loop {
            if self.take(b'+') {
                value += self.term()?;
            } else if self.take(b'-') {
                value -= self.term()?;
            } else {
                return Some(value);
            }
        }
    }

    /// `power (('*' | '/') power)*`
    fn term(&mut self) -> Option<f64> {
        let mut value = self.power()?;
        loop {
            if self.take(b'*') {
                value *= self.power()?;
            } else if self.take(b'/') {
                let divisor = self.power()?;
                if divisor == 0.0 {
                    return None;
                }
                value /= divisor;
            } else {
                return Some(value);
            }
        }
    }

    /// `unary ('^' power)?`, right-associative, with a capped exponent.
    fn power(&mut self) -> Option<f64> {
        let base = self.unary()?;
        if self.take(b'^') {
            let exponent = self.power()?;
            if exponent.abs() > MAXIMUM_EXPONENT {
                return None;
            }
            return Some(base.powf(exponent));
        }
        Some(base)
    }

    /// `'-' unary | '(' expression ')' | number`
    fn unary(&mut self) -> Option<f64> {
        if self.take(b'-') {
            return self.unary().map(|value| -value);
        }
        if self.take(b'(') {
            self.depth += 1;
            if self.depth > MAXIMUM_DEPTH {
                return None;
            }
            let value = self.expression()?;
            self.depth -= 1;
            return self.take(b')').then_some(value);
        }
        self.number()
    }

    /// A number: digits, one decimal mark, and in a point-decimal language,
    /// thousands grouped by commas in strict place only (`1,000`, `12,345.5`).
    fn number(&mut self) -> Option<f64> {
        self.skip_spaces();
        let mut digits = String::new();
        let mut decimal = false;
        // Digits since the number began or since the last group's comma.
        let mut run = 0usize;
        let mut grouped = false;
        while let Some(&byte) = self.text.get(self.position) {
            let is_mark = byte == b'.' || (byte == b',' && self.comma_decimal);
            if byte.is_ascii_digit() {
                digits.push(byte as char);
                run += 1;
            } else if is_mark {
                if decimal || (grouped && run != 3) {
                    return None;
                }
                decimal = true;
                digits.push('.');
            } else if byte == b',' {
                let rest = &self.text[self.position + 1..];
                let three = rest.len() >= 3 && rest[..3].iter().all(u8::is_ascii_digit);
                let first = (1..=3).contains(&run) && !grouped;
                let next = run == 3 && grouped;
                if decimal
                    || !three
                    || !(first || next)
                    || rest.get(3).is_some_and(u8::is_ascii_digit)
                {
                    return None;
                }
                grouped = true;
                run = 0;
            } else {
                break;
            }
            self.position += 1;
        }
        if grouped && !decimal && run != 3 {
            return None;
        }
        digits.parse().ok()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PERCENT_OF, answer, format_number};
    use crate::locale::{Catalog, PSEUDO_TAG, offered_languages};

    fn value(query: &str) -> Option<String> {
        answer(query, Catalog::english()).map(|answer| answer.value)
    }

    fn french(query: &str) -> Option<String> {
        let catalog = Catalog::bundled("fr").expect("bundled");
        answer(query, catalog).map(|answer| answer.value)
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
        let colour = answer("#f28c28", Catalog::english()).expect("a colour");
        assert_eq!(colour.value, "rgb(242, 140, 40)");
        assert_eq!(colour.swatch, Some((242, 140, 40)));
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
