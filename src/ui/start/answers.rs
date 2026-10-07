//! Offline answers to what is typed: arithmetic (`+ - * / ^` and brackets),
//! `N% of M`, and colours (`#RRGGBB` to `rgb(...)` and back). Evaluation runs
//! on the UI thread as the person types, so it is bounded: a capped input, one
//! linear pass, a capped nesting depth, and a capped exponent.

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

/// The answer to `query`, if it is a question Start can answer.
pub(super) fn answer(query: &str) -> Option<Answer> {
    let query = query.trim();
    if query.is_empty() || query.len() > MAXIMUM_LENGTH {
        return None;
    }
    colour_answer(query)
        .or_else(|| percent_answer(query))
        .or_else(|| arithmetic_answer(query))
}

fn arithmetic_answer(query: &str) -> Option<Answer> {
    // A bare number is not a question.
    let has_operator = query
        .char_indices()
        .any(|(index, character)| "+*/^()".contains(character) || (character == '-' && index > 0));
    if !has_operator {
        return None;
    }
    let mut parser = Parser {
        text: query.as_bytes(),
        position: 0,
        depth: 0,
    };
    let value = parser.expression()?;
    parser.skip_spaces();
    if parser.position != parser.text.len() || !value.is_finite() {
        return None;
    }
    Some(Answer {
        echo: format!("{query} ="),
        value: format_number(value),
        swatch: None,
    })
}

/// `15% of 80`.
fn percent_answer(query: &str) -> Option<Answer> {
    let lower = query.to_ascii_lowercase();
    let (percent, of) = lower.split_once("% of ")?;
    let percent: f64 = percent.trim().parse().ok()?;
    let of: f64 = of.trim().parse().ok()?;
    let value = percent / 100.0 * of;
    value.is_finite().then(|| Answer {
        echo: format!("{query} ="),
        value: format_number(value),
        swatch: None,
    })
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

    fn number(&mut self) -> Option<f64> {
        self.skip_spaces();
        let start = self.position;
        while self
            .text
            .get(self.position)
            .is_some_and(|byte| byte.is_ascii_digit() || *byte == b'.')
        {
            self.position += 1;
        }
        std::str::from_utf8(&self.text[start..self.position])
            .ok()?
            .parse()
            .ok()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{answer, format_number};

    fn value(query: &str) -> Option<String> {
        answer(query).map(|answer| answer.value)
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
    fn percentages_and_colours_answer() {
        assert_eq!(value("15% of 80"), Some("12".to_owned()));
        let colour = answer("#f28c28").expect("a colour");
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
            if let Some(found) = answer(&query) {
                let shown = found.value.to_ascii_lowercase();
                assert!(
                    !shown.contains("nan") && !shown.contains("inf"),
                    "{query:?} -> {shown}"
                );
            }
        }
    }
}
