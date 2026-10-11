//! Reading numbers and arithmetic as the language writes them: a bounded
//! recursive-descent parser (a capped nesting depth and exponent), whole
//! readings that must leave nothing unread, and a number at the start of a
//! text with what follows it.

/// The deepest bracket nesting, and the largest exponent.
const MAXIMUM_DEPTH: usize = 32;
const MAXIMUM_EXPONENT: f64 = 1024.0;

/// `read` over the whole of `text`, which must leave nothing unread.
pub(super) fn whole_number_value(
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

/// A number at the start of `text`, perhaps negative, read as the language
/// reads numbers, and the text after it.
pub(super) fn read_number_prefix(text: &str, comma_decimal: bool) -> Option<(f64, &str)> {
    let trimmed = text.trim_start();
    let (negative, digits) = match trimmed.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, trimmed),
    };
    let mut parser = Parser {
        text: digits.as_bytes(),
        position: 0,
        depth: 0,
        comma_decimal,
    };
    let value = parser.number()?;
    let rest = &digits[parser.position..];
    Some((if negative { -value } else { value }, rest))
}

/// A recursive-descent parser over ASCII arithmetic.
pub(super) struct Parser<'a> {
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
    pub(super) fn expression(&mut self) -> Option<f64> {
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
    pub(super) fn number(&mut self) -> Option<f64> {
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
