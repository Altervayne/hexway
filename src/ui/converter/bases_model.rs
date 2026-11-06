//! The Number bases page's state as pure data: one whole number of up to 64
//! bits, and the four rows that write it (BIN, OCT, DEC, HEX). A row takes
//! only the digits of its base. The row typed in keeps its text exactly as
//! typed, leading zeros included; the others are written from the number, in
//! the form Start's answers write it (hexadecimal in capitals, no prefix). A
//! row whose digits are more than 64 bits is refused: it keeps its text and
//! the others stay on the last number.

// -- Crate Imports --
use crate::ui::controls::TextEdit;
use crate::ui::start::converter_core::written;

/// The bases the rows write, with their names: code, the same in every
/// language.
const BASES: [(u32, &str); 4] = [(2, "BIN"), (8, "OCT"), (10, "DEC"), (16, "HEX")];

/// The number the page opens on before an answer hands it one.
const OPENING: u64 = 255;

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
/// underscores that group them left out, and the base's prefix cut. `None`
/// when something else is in it.
fn grouped_digits(text: &str, base: u32) -> Option<String> {
    let compact: String = text.chars().filter(|character| !character.is_whitespace() && *character != '_').collect();
    let prefix = prefix_of(base);
    let digits = match compact.get(..prefix.len()) {
        Some(start) if !prefix.is_empty() && start.eq_ignore_ascii_case(prefix) => &compact[prefix.len()..],
        _ => compact.as_str(),
    };
    digits.chars().all(|character| character.is_digit(base)).then(|| digits.to_owned())
}

/// How many characters of `text` are neither a digit of `base` nor a grouping.
fn strangers(text: &str, base: u32) -> usize {
    text.chars().filter(|character| !character.is_digit(base) && !character.is_whitespace() && *character != '_').count()
}

/// The Number bases page's state.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct BasesModel {
    /// The number shown; `None` while the row typed in is empty.
    value: Option<u64>,
    rows: [TextEdit; 4],
    /// The row refused, if one is: its digits are past 64 bits.
    refused: Option<usize>,
}

impl Default for BasesModel {
    fn default() -> BasesModel {
        BasesModel::showing(OPENING)
    }
}

impl BasesModel {
    /// The page showing `value`, every row written from it.
    pub(in crate::ui) fn showing(value: u64) -> BasesModel {
        BasesModel { value: Some(value), rows: BASES.map(|(base, _)| TextEdit::with_text(&written(value, base))), refused: None }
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
    pub(in crate::ui) fn value(&self) -> Option<u64> {
        self.value
    }

    pub(in crate::ui) fn row(&self, at: usize) -> &TextEdit {
        &self.rows[at]
    }

    /// Whether row `at` is the one refused.
    pub(in crate::ui) fn is_refused(&self, at: usize) -> bool {
        self.refused == Some(at)
    }

    /// Edit row `at` with `apply`. An edit that would put a character that is
    /// not a digit of the row's base in it is undone. When the text changes it
    /// is read: a number replaces the one shown and the other rows follow it,
    /// no text empties them, and digits past 64 bits refuse the row. Reports
    /// whether anything the row draws changed.
    pub(in crate::ui) fn edit(&mut self, at: usize, apply: impl FnOnce(&mut TextEdit) -> bool) -> bool {
        let base = BASES[at].0;
        let held = self.rows[at].clone();
        let changed = apply(&mut self.rows[at]);
        if !self.rows[at].text().chars().all(|character| character.is_digit(base)) {
            let text = self.rows[at].text();
            match grouped_digits(text, base) {
                Some(digits) => self.rows[at] = TextEdit::with_text(&digits),
                // One key that is no digit is not taken; text with more that
                // is not digits is kept and refused, so nothing is lost unseen.
                None if strangers(text, base) <= 1 => {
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
        let text = self.rows[at].text();
        match (text.is_empty(), u64::from_str_radix(text, base)) {
            (true, _) => (self.value, self.refused) = (None, None),
            (false, Ok(value)) => (self.value, self.refused) = (Some(value), None),
            (false, Err(_)) => self.refused = Some(at),
        }
        for (other, (other_base, _)) in BASES.into_iter().enumerate().filter(|(other, _)| *other != at) {
            let shown = self.value.map(|value| written(value, other_base)).unwrap_or_default();
            if self.rows[other].text() != shown {
                self.rows[other] = TextEdit::with_text(&shown);
            }
        }
        changed
    }

    /// The code row `at` copies: the number written in its base, whatever
    /// zeros it was typed with. `None` while the row is refused or there is no
    /// number.
    pub(in crate::ui) fn code(&self, at: usize) -> Option<String> {
        let value = self.value.filter(|_| !self.is_refused(at))?;
        Some(written(value, BASES[at].0))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::BasesModel;

    fn typed(model: &mut BasesModel, at: usize, text: &str) {
        model.edit(at, |edit| edit.select_all());
        model.edit(at, |edit| edit.insert(text));
    }

    fn texts(model: &BasesModel) -> Vec<String> {
        (0..4).map(|at| model.row(at).text().to_owned()).collect()
    }

    #[test]
    fn the_page_opens_on_255_written_in_four_bases() {
        let model = BasesModel::default();
        assert_eq!(texts(&model), ["11111111", "377", "255", "FF"]);
        assert_eq!(model.code(3).as_deref(), Some("FF"), "Start's answer for 255 in hex");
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
    fn sixty_four_bits_are_the_most_and_one_more_refuses_the_row() {
        let mut model = BasesModel::default();
        typed(&mut model, 2, "18446744073709551615");
        assert_eq!(model.value(), Some(u64::MAX));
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
        assert_eq!(model.value(), Some(u64::MAX));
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
