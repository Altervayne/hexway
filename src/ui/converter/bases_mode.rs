//! How the Number bases page reads and writes a signed number: in two's
//! complement at a width of 8, 16, 32 or 64 bits, or with a plain minus sign.
//! In two's complement the decimal row shows the signed value and the others
//! the bit pattern at the width; a decimal outside the signed range, or a
//! pattern wider than the width, is refused. With a minus sign every row shows
//! the sign and the magnitude, up to what 64 bits hold.

// -- Crate Imports --
use crate::ui::start::converter_core::written;

/// How negative numbers are written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) enum Mode {
    #[default]
    TwosComplement,
    MinusSign,
}

impl Mode {
    /// The modes, in the order the page's choice lists them.
    pub(in crate::ui) const ALL: [Mode; 2] = [Mode::TwosComplement, Mode::MinusSign];
}

/// The width of a two's complement number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) enum Width {
    Eight,
    Sixteen,
    ThirtyTwo,
    #[default]
    SixtyFour,
}

impl Width {
    /// The widths, in the order the page's choice lists them.
    pub(in crate::ui) const ALL: [Width; 4] = [Width::Eight, Width::Sixteen, Width::ThirtyTwo, Width::SixtyFour];

    pub(in crate::ui) fn bits(self) -> u32 {
        match self {
            Width::Eight => 8,
            Width::Sixteen => 16,
            Width::ThirtyTwo => 32,
            Width::SixtyFour => 64,
        }
    }
}

/// What reading a row's text gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reading {
    /// No digits yet: empty, or a lone sign.
    Nothing,
    Value(i128),
    /// Digits that do not fit the mode and width.
    Refused,
}

/// The mode and width the page writes and reads numbers in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) struct Format {
    pub(in crate::ui) mode: Mode,
    pub(in crate::ui) width: Width,
}

impl Format {
    /// Two's complement at 64 bits, how Start writes a negative number.
    pub(super) const TWOS_64: Format = Format { mode: Mode::TwosComplement, width: Width::SixtyFour };
    pub(super) const MINUS: Format = Format { mode: Mode::MinusSign, width: Width::SixtyFour };

    /// Whether the page offers a width: only two's complement has one.
    pub(in crate::ui) fn has_width(self) -> bool {
        self.mode == Mode::TwosComplement
    }

    /// Whether a row in `base` takes a leading minus sign.
    pub(super) fn accepts_sign(self, base: u32) -> bool {
        self.mode == Mode::MinusSign || base == 10
    }

    /// The smallest and the largest number the format holds.
    pub(in crate::ui) fn range(self) -> (i128, i128) {
        match self.mode {
            Mode::TwosComplement => (-(1_i128 << (self.width.bits() - 1)), (1_i128 << (self.width.bits() - 1)) - 1),
            Mode::MinusSign => (-i128::from(u64::MAX), i128::from(u64::MAX)),
        }
    }

    pub(super) fn fits(self, value: i128) -> bool {
        let (least, most) = self.range();
        (least..=most).contains(&value)
    }

    /// `value` as a reading: itself when it fits, else refused.
    pub(super) fn check(self, value: i128) -> Reading {
        if self.fits(value) { Reading::Value(value) } else { Reading::Refused }
    }

    /// `value`, which fits, written in `base`.
    pub(super) fn write(self, value: i128, base: u32) -> String {
        match self.mode {
            Mode::MinusSign => {
                let sign = if value < 0 { "-" } else { "" };
                format!("{sign}{}", written(value.unsigned_abs() as u64, base))
            }
            Mode::TwosComplement if base == 10 => value.to_string(),
            Mode::TwosComplement => written((value as u128 & self.mask()) as u64, base),
        }
    }

    /// `text`, whose characters are the row's digits behind an optional minus
    /// sign, read in `base`.
    pub(super) fn read(self, text: &str, base: u32) -> Reading {
        let (negative, digits) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        if digits.is_empty() {
            return Reading::Nothing;
        }
        let Ok(magnitude) = u64::from_str_radix(digits, base) else {
            return Reading::Refused;
        };
        let magnitude = i128::from(magnitude);
        match self.mode {
            Mode::MinusSign => Reading::Value(if negative { -magnitude } else { magnitude }),
            Mode::TwosComplement if base == 10 => self.check(if negative { -magnitude } else { magnitude }),
            Mode::TwosComplement if negative || magnitude as u128 > self.mask() => Reading::Refused,
            Mode::TwosComplement => {
                let sign_bit = 1_i128 << (self.width.bits() - 1);
                Reading::Value(if magnitude & sign_bit != 0 { magnitude - (sign_bit << 1) } else { magnitude })
            }
        }
    }

    /// The bits of the width.
    fn mask(self) -> u128 {
        (1_u128 << self.width.bits()) - 1
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Format, Mode, Reading, Width};

    fn twos(width: Width) -> Format {
        Format { mode: Mode::TwosComplement, width }
    }

    #[test]
    fn two_s_complement_writes_the_pattern_at_every_width_and_the_signed_value_in_decimal() {
        for (width, value, pattern) in [
            (Width::Eight, -10, "F6"),
            (Width::Eight, -1, "FF"),
            (Width::Eight, -128, "80"),
            (Width::Eight, 127, "7F"),
            (Width::Sixteen, -1, "FFFF"),
            (Width::Sixteen, -32768, "8000"),
            (Width::ThirtyTwo, -1, "FFFFFFFF"),
            (Width::ThirtyTwo, i128::from(i32::MIN), "80000000"),
            (Width::SixtyFour, -1, "FFFFFFFFFFFFFFFF"),
            (Width::SixtyFour, i128::from(i64::MIN), "8000000000000000"),
            (Width::SixtyFour, i128::from(i64::MAX), "7FFFFFFFFFFFFFFF"),
        ] {
            let format = twos(width);
            assert_eq!(format.write(value, 16), pattern, "{width:?} {value}");
            assert_eq!(format.write(value, 10), value.to_string());
            assert_eq!(format.read(pattern, 16), Reading::Value(value), "{width:?} {pattern}");
            assert_eq!(format.read(&value.to_string(), 10), Reading::Value(value), "{width:?} {value}");
        }
        assert_eq!(twos(Width::Eight).write(-10, 2), "11110110");
        assert_eq!(twos(Width::Eight).write(-10, 8), "366");
    }

    #[test]
    fn two_s_complement_refuses_what_the_width_cannot_hold() {
        let eight = twos(Width::Eight);
        assert_eq!(eight.read("-129", 10), Reading::Refused);
        assert_eq!(eight.read("128", 10), Reading::Refused);
        assert_eq!(eight.read("100", 16), Reading::Refused, "a ninth bit");
        assert_eq!(eight.read("111111111", 2), Reading::Refused);
        assert_eq!(eight.read("-1", 16), Reading::Refused);
        assert_eq!(twos(Width::SixtyFour).read("9223372036854775808", 10), Reading::Refused);
        assert_eq!(twos(Width::SixtyFour).read("-9223372036854775809", 10), Reading::Refused);
        assert_eq!(twos(Width::SixtyFour).read("18446744073709551616", 10), Reading::Refused);
        assert_eq!(twos(Width::SixtyFour).read("10000000000000000", 16), Reading::Refused);
    }

    #[test]
    fn the_minus_sign_mode_writes_a_sign_and_a_magnitude_in_every_base() {
        let format = Format { mode: Mode::MinusSign, width: Width::Eight };
        assert_eq!(format.write(-10, 10), "-10");
        assert_eq!(format.write(-10, 16), "-A");
        assert_eq!(format.write(-10, 2), "-1010");
        assert_eq!(format.write(-10, 8), "-12");
        assert_eq!(format.read("-A", 16), Reading::Value(-10));
        let most = i128::from(u64::MAX);
        assert_eq!(format.read("18446744073709551615", 10), Reading::Value(most));
        assert_eq!(format.read("-18446744073709551615", 10), Reading::Value(-most));
        assert_eq!(format.read("-18446744073709551616", 10), Reading::Refused);
        assert_eq!(format.write(-most, 16), "-FFFFFFFFFFFFFFFF");
    }

    #[test]
    fn a_lone_sign_and_no_digits_read_as_nothing_yet() {
        assert_eq!(Format::TWOS_64.read("", 10), Reading::Nothing);
        assert_eq!(Format::TWOS_64.read("-", 10), Reading::Nothing);
        assert_eq!(Format::MINUS.read("-", 2), Reading::Nothing);
    }

    #[test]
    fn only_the_decimal_row_takes_a_sign_in_two_s_complement() {
        for base in [2, 8, 16] {
            assert!(!Format::TWOS_64.accepts_sign(base));
            assert!(Format::MINUS.accepts_sign(base));
        }
        assert!(Format::TWOS_64.accepts_sign(10));
        assert!(Format::TWOS_64.has_width() && !Format::MINUS.has_width());
    }
}
