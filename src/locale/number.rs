//! Numbers the way the active language writes them: a whole number in a
//! sentence grouped by thousands from four digits, and a decimal with the
//! language's mark. Numbers follow Hexway's language, not the regional
//! format, so one setting explains every number the person sees.

// -- Crate Imports --
use super::catalog::{Catalog, Grouping};

/// `value` written out, grouped from four digits.
pub(super) fn format_integer(value: u64, grouping: Grouping) -> String {
    let digits = value.to_string();
    let separator = match grouping {
        Grouping::None => return digits,
        Grouping::Comma => ',',
        Grouping::Space => '\u{a0}',
    };
    if digits.len() < 4 {
        return digits;
    }
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3 * 2);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            grouped.push(separator);
        }
        grouped.push(digit);
    }
    grouped
}

impl Catalog {
    /// A decimal written with `.`, written again with the catalog's mark.
    /// Never grouped: such a number may be copied and pasted.
    pub fn decimal_text(&self, written_with_point: &str) -> String {
        if self.decimal == '.' {
            written_with_point.to_owned()
        } else {
            written_with_point.replace('.', &self.decimal.to_string())
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::format_integer;
    use crate::locale::catalog::Grouping;

    #[test]
    fn thousands_group_from_four_digits_only_where_the_language_groups() {
        assert_eq!(format_integer(8192, Grouping::None), "8192");
        assert_eq!(format_integer(8192, Grouping::Space), "8\u{a0}192");
        assert_eq!(format_integer(999, Grouping::Space), "999");
        assert_eq!(format_integer(1_234_567, Grouping::Comma), "1,234,567");
        assert_eq!(format_integer(0, Grouping::Comma), "0");
    }
}
