//! The Number bases page's state as pure data: one whole number, signed, and
//! the four rows that write it (BIN, OCT, DEC, HEX). A row takes only the
//! digits of its base, and a leading minus sign where the format allows one
//! (`bases_mode`). The row typed in keeps its text exactly as typed, leading
//! zeros included; the others are written from the number, in the form Start's
//! answers write it (hexadecimal in capitals, no prefix). A row whose number
//! the format cannot hold is refused: it keeps its text and the others stay on
//! the last number.

// -- Crate Imports --
use super::bases_mode::{Format, Mode, Reading, Width};
use crate::ui::controls::TextEdit;

/// The bases the rows write, with their names: code, the same in every
/// language.
const BASES: [(u32, &str); 4] = [(2, "BIN"), (8, "OCT"), (10, "DEC"), (16, "HEX")];

/// The number the page opens on before an answer hands it one.
const OPENING: i128 = 255;

/// The row of the decimal base, the one a number is typed in unless stated.
const DECIMAL_ROW: usize = 2;

/// The prefix a number in `base` may start with, as Start reads it.
fn prefix_of(base: u32) -> &'static str {
    match base {
        2 => "0b",
        8 => "0o",
        16 => "0x",
        _ => "",
    }
}

/// `text` as the digits of `base` alone: spaces, no-break spaces and
/// underscores that group them left out, and the base's prefix cut, behind the
/// minus sign when `signed`. `None` when something else is in it.
fn grouped_digits(text: &str, base: u32, signed: bool) -> Option<String> {
    let compact: String = text.chars().filter(|character| !character.is_whitespace() && *character != '_').collect();
    let (sign, body) = match compact.strip_prefix('-') {
        Some(rest) if signed => ("-", rest),
        _ => ("", compact.as_str()),
    };
    let prefix = prefix_of(base);
    let digits = match body.get(..prefix.len()) {
        Some(start) if !prefix.is_empty() && start.eq_ignore_ascii_case(prefix) => &body[prefix.len()..],
        _ => body,
    };
    digits.chars().all(|character| character.is_digit(base)).then(|| format!("{sign}{digits}"))
}

/// How many characters of `text` are neither a digit of `base`, nor a grouping,
/// nor the minus sign a row that is `signed` starts with.
fn strangers(text: &str, base: u32, signed: bool) -> usize {
    let body = text.trim_start();
    let body = if signed { body.strip_prefix('-').unwrap_or(body) } else { body };
    body.chars().filter(|character| !character.is_digit(base) && !character.is_whitespace() && *character != '_').count()
}

/// Whether `text` is only the digits of `base`, behind a minus sign when
/// `signed`.
fn is_plain(text: &str, base: u32, signed: bool) -> bool {
    let digits = if signed { text.strip_prefix('-').unwrap_or(text) } else { text };
    digits.chars().all(|character| character.is_digit(base))
}

/// The Number bases page's state.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct BasesModel {
    /// The number shown; `None` while the row typed in has no digits.
    value: Option<i128>,
    rows: [TextEdit; 4],
    /// The row refused, if one is: its number does not fit the format.
    refused: Option<usize>,
    format: Format,
    /// The row last typed in, the one a change of format refuses.
    source: usize,
}

impl Default for BasesModel {
    fn default() -> BasesModel {
        BasesModel::showing(OPENING, Format::default(), DECIMAL_ROW)
    }
}

impl BasesModel {
    /// The page showing `value` in `format`, every row written from it, with
    /// `source` the row it was typed in.
    fn showing(value: i128, format: Format, source: usize) -> BasesModel {
        BasesModel {
            value: Some(value),
            rows: BASES.map(|(base, _)| TextEdit::with_text(&format.write(value, base))),
            refused: None,
            format,
            source,
        }
    }

    /// The page as an answer in Start opens it: on `value`, typed in row
    /// `source`, keeping the format chosen when the number fits it. A negative
    /// number is Start's 64-bit two's complement; one that two's complement
    /// at 64 bits cannot hold is shown with a minus sign.
    pub(in crate::ui) fn opened_on(&self, value: i128, source: usize) -> BasesModel {
        let format = if value >= 0 && self.format.fits(value) {
            self.format
        } else if Format::TWOS_64.fits(value) {
            Format::TWOS_64
        } else {
            Format::MINUS
        };
        BasesModel::showing(value, format, source)
    }

    /// Row `at`'s name.
    pub(in crate::ui) fn label(at: usize) -> &'static str {
        BASES[at].1
    }

    /// The number of rows.
    pub(in crate::ui) fn count() -> usize {
        BASES.len()
    }

    /// The row that writes `base`, if one does.
    pub(in crate::ui) fn row_of(base: u32) -> Option<usize> {
        BASES.iter().position(|(held, _)| *held == base)
    }

    #[cfg(test)]
    pub(in crate::ui) fn value(&self) -> Option<i128> {
        self.value
    }

    pub(in crate::ui) fn row(&self, at: usize) -> &TextEdit {
        &self.rows[at]
    }

    pub(in crate::ui) fn format(&self) -> Format {
        self.format
    }

    /// Whether row `at` is the one refused.
    pub(in crate::ui) fn is_refused(&self, at: usize) -> bool {
        self.refused == Some(at)
    }

    /// Edit row `at` with `apply`. An edit that would put a character that is
    /// not a digit of the row's base in it is undone, the minus sign being
    /// one only at the start of a row that takes it. When the text changes it
    /// is read: a number replaces the one shown and the other rows follow it,
    /// no digits empty them, and a number the format cannot hold refuses the
    /// row. Reports whether anything the row draws changed.
    pub(in crate::ui) fn edit(&mut self, at: usize, apply: impl FnOnce(&mut TextEdit) -> bool) -> bool {
        let base = BASES[at].0;
        let signed = self.format.accepts_sign(base);
        let held = self.rows[at].clone();
        let changed = apply(&mut self.rows[at]);
        if !is_plain(self.rows[at].text(), base, signed) {
            let text = self.rows[at].text();
            match grouped_digits(text, base, signed) {
                Some(digits) => self.rows[at] = TextEdit::with_text(&digits),
                // One key that is no digit is not taken; text with more that
                // is not digits is kept and refused, so nothing is lost unseen.
                None if strangers(text, base, signed) <= 1 => {
                    self.rows[at] = held;
                    return false;
                }
                None => {
                    self.refused = Some(at);
                    return changed;
                }
            }
        }
        if self.rows[at].text() == held.text() {
            return changed;
        }
        self.source = at;
        match self.format.read(self.rows[at].text(), base) {
            Reading::Nothing => (self.value, self.refused) = (None, None),
            Reading::Value(value) => (self.value, self.refused) = (Some(value), None),
            Reading::Refused => self.refused = Some(at),
        }
        self.write_others(at);
        changed
    }

    /// Write every row but `kept` from the number, unless it is one the
    /// format cannot hold.
    fn write_others(&mut self, kept: usize) {
        if self.value.is_some_and(|value| !self.format.fits(value)) {
            return;
        }
        for (other, (other_base, _)) in BASES.into_iter().enumerate().filter(|(other, _)| *other != kept) {
            let shown = self.value.map(|value| self.format.write(value, other_base)).unwrap_or_default();
            if self.rows[other].text() != shown {
                self.rows[other] = TextEdit::with_text(&shown);
            }
        }
    }

    /// Use `mode`, the number staying. Reports whether the mode changed.
    pub(in crate::ui) fn set_mode(&mut self, mode: Mode) -> bool {
        self.set_format(Format { mode, ..self.format })
    }

    /// Use `width`, the number staying. Reports whether the width changed.
    pub(in crate::ui) fn set_width(&mut self, width: Width) -> bool {
        self.set_format(Format { width, ..self.format })
    }

    /// Read the number again in `format`: every row is written from it when it
    /// fits, else the row typed in is refused and the others stay as they
    /// were. A row refused before is read again from its text.
    fn set_format(&mut self, format: Format) -> bool {
        if format == self.format {
            return false;
        }
        self.format = format;
        let reading = if self.refused.is_some() {
            format.read(self.rows[self.source].text(), BASES[self.source].0)
        } else {
            self.value.map_or(Reading::Nothing, |value| format.check(value))
        };
        match reading {
            Reading::Nothing => {
                (self.value, self.refused) = (None, None);
                self.rows = BASES.map(|_| TextEdit::with_text(""));
            }
            Reading::Value(value) => {
                (self.value, self.refused) = (Some(value), None);
                self.rows = BASES.map(|(base, _)| TextEdit::with_text(&format.write(value, base)));
            }
            Reading::Refused => self.refused = Some(self.source),
        }
        true
    }

    /// The code row `at` copies: the number written in its base, whatever
    /// zeros it was typed with. `None` while the row is refused, the format
    /// cannot hold the number, or there is no number.
    pub(in crate::ui) fn code(&self, at: usize) -> Option<String> {
        let value = self.value.filter(|value| self.format.fits(*value) && !self.is_refused(at))?;
        Some(self.format.write(value, BASES[at].0))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::BasesModel;
    use crate::ui::converter::bases_mode::{Format, Mode, Width};

    fn typed(model: &mut BasesModel, at: usize, text: &str) {
        model.edit(at, |edit| edit.select_all());
        model.edit(at, |edit| edit.insert(text));
    }

    fn texts(model: &BasesModel) -> Vec<String> {
        (0..4).map(|at| model.row(at).text().to_owned()).collect()
    }

    fn minus_model() -> BasesModel {
        let mut model = BasesModel::default();
        model.set_mode(Mode::MinusSign);
        model
    }

    fn at_width(width: Width) -> BasesModel {
        let mut model = BasesModel::default();
        model.set_width(width);
        model
    }

    #[test]
    fn the_page_opens_on_255_written_in_four_bases() {
        let model = BasesModel::default();
        assert_eq!(texts(&model), ["11111111", "377", "255", "FF"]);
        assert_eq!(model.code(3).as_deref(), Some("FF"), "Start's answer for 255 in hex");
        assert_eq!(model.format(), Format::TWOS_64);
    }

    #[test]
    fn each_row_converts_into_the_other_three_and_keeps_its_own_text() {
        for (at, typed_text, expected) in [
            (0, "1010", ["1010", "12", "10", "A"]),
            (1, "0017", ["1111", "0017", "15", "F"]),
            (2, "4095", ["111111111111", "7777", "4095", "FFF"]),
            (3, "ff", ["11111111", "377", "255", "ff"]),
        ] {
            let mut model = BasesModel::default();
            typed(&mut model, at, typed_text);
            assert_eq!(texts(&model), expected, "row {at}");
        }
    }

    #[test]
    fn a_row_takes_only_the_digits_of_its_base() {
        let mut model = BasesModel::default();
        typed(&mut model, 0, "10");
        assert!(!model.edit(0, |edit| edit.insert("2")), "2 is no binary digit");
        assert_eq!(model.row(0).text(), "10");
        assert!(!model.edit(2, |edit| edit.insert("a")));
        assert!(!model.edit(3, |edit| edit.insert("g")));
        assert!(model.edit(3, |edit| edit.insert("Ab")));
        assert_eq!(model.code(3).as_deref(), Some("AB"), "capitals, as Start writes it");
    }

    #[test]
    fn a_paste_may_group_its_digits_and_carry_its_rows_prefix_and_junk_is_refused_in_view() {
        for (at, pasted, row_text, value) in [
            (3, "0xFF", "FF", 255),
            (3, "0XFF", "FF", 255),
            (0, "0b1010", "1010", 10),
            (1, "0o17", "17", 15),
            (2, "1 000", "1000", 1000),
            (2, "1\u{a0}000_000", "1000000", 1_000_000),
            (0, "1_0 1", "101", 5),
            (2, "- 1 0", "-10", -10),
        ] {
            let mut model = BasesModel::default();
            typed(&mut model, at, pasted);
            assert_eq!(model.row(at).text(), row_text, "{pasted:?}");
            assert_eq!(model.value(), Some(value), "{pasted:?}");
            assert!(!model.is_refused(at));
        }
        let mut model = BasesModel::default();
        typed(&mut model, 2, "12zz");
        assert!(model.is_refused(2), "text that is no number is kept and outlined, not dropped");
        assert_eq!(model.row(2).text(), "12zz");
        assert_eq!(model.row(3).text(), "FF", "the others stay on the last number");
        typed(&mut model, 0, "0x1");
        assert_eq!(model.row(0).text(), "11111111", "a lone stray key is not taken");
    }

    #[test]
    fn sixty_four_bits_are_the_most_and_one_more_refuses_the_row_in_minus_sign_mode() {
        let mut model = minus_model();
        typed(&mut model, 2, "18446744073709551615");
        assert_eq!(model.value(), Some(i128::from(u64::MAX)));
        assert_eq!(model.row(3).text(), "FFFFFFFFFFFFFFFF");
        assert!(!model.is_refused(2));
        typed(&mut model, 2, "18446744073709551616");
        assert!(model.is_refused(2), "one above");
        assert_eq!(model.row(2).text(), "18446744073709551616", "its text stays");
        assert_eq!(model.code(2), None, "nothing to copy");
        assert_eq!(model.row(3).text(), "FFFFFFFFFFFFFFFF", "the others stay on the last number");
        typed(&mut model, 3, "10000000000000000");
        assert!(model.is_refused(3));
        typed(&mut model, 3, "FFFFFFFFFFFFFFFF");
        assert!(!model.is_refused(3) && !model.is_refused(2));
        assert_eq!(model.value(), Some(i128::from(u64::MAX)));
        typed(&mut model, 2, "-18446744073709551615");
        assert_eq!(texts(&model), [format!("-{}", "1".repeat(64)), "-1777777777777777777777".to_owned(), "-18446744073709551615".to_owned(), "-FFFFFFFFFFFFFFFF".to_owned()]);
        typed(&mut model, 2, "-18446744073709551616");
        assert!(model.is_refused(2));
    }

    #[test]
    fn two_s_complement_at_64_bits_holds_the_signed_range_and_reads_a_pattern_as_a_negative() {
        let mut model = BasesModel::default();
        typed(&mut model, 3, "FFFFFFFFFFFFFFFF");
        assert_eq!(model.row(2).text(), "-1");
        typed(&mut model, 2, "-9223372036854775808");
        assert_eq!(model.row(3).text(), "8000000000000000", "i64::MIN");
        assert!(!model.is_refused(2));
        typed(&mut model, 2, "9223372036854775807");
        assert_eq!(model.row(3).text(), "7FFFFFFFFFFFFFFF", "i64::MAX");
        typed(&mut model, 2, "9223372036854775808");
        assert!(model.is_refused(2), "past the signed range, though it is 64 bits");
        typed(&mut model, 2, "-9223372036854775809");
        assert!(model.is_refused(2));
        typed(&mut model, 3, "10000000000000000");
        assert!(model.is_refused(3));
    }

    #[test]
    fn every_width_writes_a_negative_number_as_its_pattern_and_refuses_one_past_its_range() {
        for (width, least, most, pattern) in [
            (Width::Eight, "-128", "127", "FF"),
            (Width::Sixteen, "-32768", "32767", "FFFF"),
            (Width::ThirtyTwo, "-2147483648", "2147483647", "FFFFFFFF"),
            (Width::SixtyFour, "-9223372036854775808", "9223372036854775807", "FFFFFFFFFFFFFFFF"),
        ] {
            let mut model = at_width(width);
            typed(&mut model, 2, "-1");
            assert_eq!(model.row(3).text(), pattern, "{width:?}");
            typed(&mut model, 2, least);
            assert!(!model.is_refused(2), "{width:?} {least}");
            typed(&mut model, 2, most);
            assert!(!model.is_refused(2), "{width:?} {most}");
            typed(&mut model, 3, pattern);
            assert_eq!(model.row(2).text(), "-1", "{width:?}: all ones is minus one");
        }
        let mut model = at_width(Width::Eight);
        typed(&mut model, 2, "-10");
        assert_eq!(texts(&model)[..2], ["11110110", "366"]);
        assert_eq!(model.row(3).text(), "F6");
        typed(&mut model, 2, "-129");
        assert!(model.is_refused(2), "-129 does not fit 8 bits");
        typed(&mut model, 2, "128");
        assert!(model.is_refused(2));
        typed(&mut model, 3, "FF");
        assert_eq!(model.row(2).text(), "-1");
        typed(&mut model, 3, "100");
        assert!(model.is_refused(3), "nine bits at 8");
    }

    #[test]
    fn a_minus_sign_is_taken_only_at_the_start_and_only_where_the_format_allows_it() {
        let mut model = BasesModel::default();
        for at in [0, 1, 3] {
            assert!(!model.edit(at, |edit| edit.insert("-")), "row {at} takes no sign in two's complement");
        }
        typed(&mut model, 2, "10");
        assert!(!model.edit(2, |edit| edit.insert("-")), "a sign after the digits is not taken");
        assert_eq!(model.row(2).text(), "10");
        model.edit(2, |edit| edit.place_caret(0, false));
        assert!(model.edit(2, |edit| edit.insert("-")));
        assert_eq!(model.row(2).text(), "-10");
        assert!(!model.edit(2, |edit| edit.insert("-")), "one sign only");
        let mut model = minus_model();
        for at in 0..4 {
            typed(&mut model, at, "-");
            assert_eq!(model.row(at).text(), "-", "row {at}");
        }
        typed(&mut model, 3, "-a");
        assert_eq!(texts(&model), ["-1010", "-12", "-10", "-a"]);
        assert_eq!(model.code(3).as_deref(), Some("-A"));
    }

    #[test]
    fn a_lone_sign_waits_for_digits_like_an_empty_row() {
        let mut model = BasesModel::default();
        typed(&mut model, 2, "-");
        assert_eq!(model.value(), None);
        assert!(!model.is_refused(2));
        assert_eq!(texts(&model), ["", "", "-", ""]);
        assert_eq!((0..4).map(|at| model.code(at)).collect::<Vec<_>>(), [None, None, None, None]);
        typed(&mut model, 2, "-5");
        assert_eq!(model.value(), Some(-5));
        assert_eq!(model.row(3).text(), "FFFFFFFFFFFFFFFB");
    }

    #[test]
    fn a_paste_with_a_sign_in_a_row_that_takes_none_is_not_taken() {
        let mut model = BasesModel::default();
        typed(&mut model, 3, "-FF");
        assert_eq!(texts(&model), ["11111111", "377", "255", "FF"]);
        typed(&mut model, 2, "-0x10");
        assert_eq!(model.row(2).text(), "255", "a lone stray key undoes the paste");
        typed(&mut model, 2, "-0xg1");
        assert_eq!(model.row(2).text(), "-0xg1", "more than one: kept and refused");
        assert!(model.is_refused(2));
        let mut model = minus_model();
        typed(&mut model, 3, "-0xFF");
        assert_eq!(model.row(3).text(), "-FF");
        assert_eq!(model.value(), Some(-255));
        typed(&mut model, 0, "- 0b 1010");
        assert_eq!(model.row(0).text(), "-1010");
        assert_eq!(model.value(), Some(-10));
    }

    #[test]
    fn a_change_of_width_reads_the_number_again_when_it_fits_and_refuses_the_row_when_not() {
        let mut model = BasesModel::default();
        typed(&mut model, 2, "-2");
        assert!(model.set_width(Width::Eight));
        assert_eq!(texts(&model), ["11111110", "376", "-2", "FE"]);
        assert!(model.set_width(Width::SixtyFour));
        assert_eq!(model.row(3).text(), "FFFFFFFFFFFFFFFE", "the number stayed, not the pattern");
        typed(&mut model, 2, "200");
        assert!(model.set_width(Width::Eight));
        assert!(model.is_refused(2), "200 is past 127");
        assert_eq!(model.row(3).text(), "C8", "the others stay as they were");
        assert_eq!(model.code(3), None, "nothing is copied at a width that cannot hold it");
        typed(&mut model, 3, "1");
        assert_eq!(model.value(), Some(1));
        assert!(!model.set_width(Width::Eight), "same width, nothing changes");
        typed(&mut model, 2, "200");
        assert!(model.set_width(Width::Sixteen));
        assert!(!model.is_refused(2), "a refused row is read again at the wider width");
        assert_eq!(texts(&model), ["11001000", "310", "200", "C8"]);
    }

    #[test]
    fn a_change_of_mode_keeps_the_number_and_refuses_one_two_s_complement_cannot_hold() {
        let mut model = BasesModel::default();
        typed(&mut model, 2, "-10");
        assert!(model.set_mode(Mode::MinusSign));
        assert_eq!(texts(&model), ["-1010", "-12", "-10", "-A"]);
        typed(&mut model, 2, "18446744073709551615");
        assert!(model.set_mode(Mode::TwosComplement));
        assert!(model.is_refused(2), "past the signed 64-bit range");
        assert!(model.set_mode(Mode::MinusSign));
        assert!(!model.is_refused(2));
        assert_eq!(model.row(3).text(), "FFFFFFFFFFFFFFFF");
        model.edit(2, |edit| edit.select_all());
        model.edit(2, |edit| edit.backspace());
        assert!(model.set_mode(Mode::TwosComplement));
        assert_eq!(texts(&model), ["", "", "", ""]);
    }

    #[test]
    fn an_answer_opens_the_page_on_a_format_that_holds_its_number() {
        let at_eight = at_width(Width::Eight);
        assert_eq!(at_eight.opened_on(100, 2).format(), Format { mode: Mode::TwosComplement, width: Width::Eight }, "fits, so the choice stays");
        assert_eq!(at_eight.opened_on(255, 3).format(), Format::TWOS_64, "wider");
        assert_eq!(at_eight.opened_on(-10, 2).format(), Format::TWOS_64, "Start's negatives are 64 bits");
        assert_eq!(at_eight.opened_on(-10, 2).row(3).text(), "FFFFFFFFFFFFFFF6");
        assert_eq!(BasesModel::default().opened_on(i128::from(u64::MAX), 3).format(), Format::MINUS, "past what two's complement holds");
        assert_eq!(BasesModel::default().opened_on(i128::from(u64::MAX), 3).row(2).text(), "18446744073709551615");
        assert_eq!(minus_model().opened_on(255, 3).format(), Format::MINUS, "the minus sign stays when it holds the number");
        assert_eq!(minus_model().opened_on(-10, 2).format(), Format::TWOS_64);
    }

    #[test]
    fn an_empty_row_empties_the_others_and_has_nothing_to_copy() {
        let mut model = BasesModel::default();
        model.edit(2, |edit| edit.select_all());
        model.edit(2, |edit| edit.backspace());
        assert_eq!(texts(&model), ["", "", "", ""]);
        assert_eq!(model.value(), None);
        assert_eq!((0..4).map(|at| model.code(at)).collect::<Vec<_>>(), [None, None, None, None]);
        typed(&mut model, 2, "0");
        assert_eq!(texts(&model), ["0", "0", "0", "0"]);
    }
}
