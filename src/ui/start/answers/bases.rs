//! A whole number written in another base: `255 in hex`, `0xff to bin`,
//! `ff hex to dec`, `1010 bin to dec`. Not units: the target must be exactly
//! the name of a base, which is how a base is told from a unit. The number is
//! an integer from 0 to 2^64 - 1 read digit by digit, never through a float,
//! so a decimal point, an exponent, a sign or a number past 64 bits gives no
//! answer. Spaces, underscores and a comma in groups of three (where the
//! language's decimal mark is a point) group the digits of the input; the answer is ungrouped, hexadecimal in capitals,
//! without a prefix. A string of letters and digits with no stated base is
//! decimal, so `ff in bin` gives no answer.

// -- Crate Imports --
use super::joins::{equals_word, places, words};
use super::unit_names::{normalized, spaced};
use super::converter_core::Prefill;
use super::{Answer, ECHO};
use crate::locale::{Catalog, TextKey};

/// The bases and the names the catalog gives them: base 2, 8, 10 and 16.
const BASES: [(u32, TextKey); 4] = [
    (2, TextKey::new("answer.base_binary")),
    (8, TextKey::new("answer.base_octal")),
    (10, TextKey::new("answer.base_decimal")),
    (16, TextKey::new("answer.base_hexadecimal")),
];

/// The conversion `query` asks for between two bases, in `catalog`'s words.
pub(super) fn conversion(query: &str, catalog: &Catalog) -> Option<Answer> {
    let text = spaced(query);
    for place in places(&text, catalog) {
        let Some(target) = base_named(place.right, catalog) else {
            continue;
        };
        let Some((value, typed_base)) = read_value(place.left, catalog) else {
            continue;
        };
        let join = match place.join {
            "=" => equals_word(catalog),
            join => join,
        };
        let expression = format!("{} {join} {}", place.left.trim(), place.right);
        return Some(Answer {
            open_with: Some(Prefill::Bases { value, base: typed_base }),
            ..Answer::plain(catalog.fill(ECHO, [&expression]), written(value, target))
        });
    }
    None
}

/// The base `text` names, in `catalog`'s language or English.
fn base_named(text: &str, catalog: &Catalog) -> Option<u32> {
    let folded = normalized(text);
    BASES.iter().find_map(|(base, key)| {
        words(catalog, *key)
            .iter()
            .any(|word| normalized(word) == folded)
            .then_some(*base)
    })
}

/// The number `left` holds and the base it is written in, stated by a word
/// after it (`ff hex`) or by a prefix (`0xff`), else decimal.
pub(super) fn read_value(left: &str, catalog: &Catalog) -> Option<(u64, u32)> {
    let left = left.trim();
    let (digits, stated) = match left.rsplit_once(' ') {
        Some((digits, word)) => match base_named(word, catalog) {
            Some(base) => (digits, Some(base)),
            None => (left, None),
        },
        None => (left, None),
    };
    let spaced_out: String = digits.chars().filter(|&character| character != ' ' && character != '_').collect();
    // A comma groups thousands, in threes, only where the language writes its decimal mark as a point.
    let grouped = if catalog.decimal() == '.' && spaced_out.contains(',') {
        let mut groups = spaced_out.split(',');
        let first = groups.next().unwrap_or_default();
        if first.is_empty() || first.len() > 3 || groups.any(|group| group.len() != 3) {
            return None;
        }
        spaced_out.replace(',', "")
    } else {
        spaced_out
    };
    let lower = grouped.to_ascii_lowercase();
    let prefixed = match (lower.strip_prefix("0b"), lower.strip_prefix("0o"), lower.strip_prefix("0x")) {
        (Some(rest), ..) => Some((rest, 2)),
        (_, Some(rest), _) => Some((rest, 8)),
        (.., Some(rest)) => Some((rest, 16)),
        _ => None,
    };
    // A prefix that names another base than the stated one contradicts it.
    let (digits, base) = match (stated, prefixed) {
        (Some(stated), Some((rest, base))) if stated == base => (rest, base),
        (Some(_), Some(_)) => return None,
        (Some(stated), None) => (lower.as_str(), stated),
        (None, Some((rest, base))) => (rest, base),
        (None, None) => (lower.as_str(), 10),
    };
    if digits.is_empty() || !digits.chars().all(|character| character.is_digit(base)) {
        return None;
    }
    u64::from_str_radix(digits, base).ok().map(|value| (value, base))
}

/// `value` written in `base`: hexadecimal in capitals, without a prefix.
pub(super) fn written(value: u64, base: u32) -> String {
    match base {
        2 => format!("{value:b}"),
        8 => format!("{value:o}"),
        16 => format!("{value:X}"),
        _ => value.to_string(),
    }
}
