//! Converting between units, offline: `10 km in mi`, `72 f to c`,
//! `1,5 Go en Mo`, `5 kg -> lb`. A number, a unit, a word or arrow that joins
//! them, and the unit wanted; the units are found by the names the catalog
//! gives them in the active language and in English, case and accents aside,
//! except the abbreviations whose case carries meaning (a byte is B, a bit
//! b), which match only as written. A name two units share (a gallon, a pint,
//! a ton) gives no answer, and neither do units of different kinds or an
//! abbreviation whose case says nothing: an answer is never a guess. The
//! result shows to six significant figures in the language's numbers, a
//! power of ten past the plain range, beside the unit as the language writes
//! it; the echo repeats the query, its number in the language's way, and
//! says whether a data answer's units are decimal or binary.

// -- Crate Imports --
use super::unit_table::{Category, UNITS, Unit};
use super::{Answer, ECHO, number_text, read_number_prefix};
use crate::locale::{Catalog, TemplateKey, TextKey, folded_text};

/// The words that join a value to the unit wanted, in the active language;
/// English's always join too, as do an arrow and an equals sign.
const INTO: TextKey = TextKey::new("answer.convert_into");
/// What was understood, with what its data units are.
const ECHO_NOTE: TemplateKey<2> = TemplateKey::new("answer.echo_note", ["expression", "note"]);
const DECIMAL_UNITS: TextKey = TextKey::new("answer.decimal_units");
const BINARY_UNITS: TextKey = TextKey::new("answer.binary_units");
const MIXED_UNITS: TextKey = TextKey::new("answer.mixed_units");
/// A number past the plain range: six figures times a power of ten.
const POWER: TemplateKey<2> = TemplateKey::new("answer.power", ["mantissa", "exponent"]);
/// The joins that are not words.
const ARROWS: [&str; 3] = ["->", "\u{2192}", "="];
/// The significant figures an answer shows.
const SIGNIFICANT: i32 = 6;

/// What a typed unit name names.
enum Named {
    One(&'static Unit),
    Nothing,
    /// Two units share it.
    Several,
}

/// A unit name: as compared (folded, or as written for one marked `=`), the
/// unit it names, and whether it matches only as written.
struct Name {
    text: String,
    unit: usize,
    exact: bool,
}

/// A place the query splits: the value, the unit typed before the join and
/// after it, and the join, as a word to echo.
struct Split<'a> {
    value: f64,
    from: &'a str,
    to: &'a str,
    join: &'a str,
}

/// The conversion `query` asks for, in `catalog`'s numbers and units.
pub(super) fn conversion(query: &str, catalog: &Catalog) -> Option<Answer> {
    if !query.bytes().any(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let text = spaced(query);
    let lower = text.to_ascii_lowercase();
    let comma_decimal = catalog.decimal() == ',';
    let english = Catalog::english();
    let mut joins: Vec<String> = ARROWS.iter().map(|arrow| (*arrow).to_owned()).collect();
    for words in [catalog.text(INTO), english.text(INTO)] {
        let spaced = words
            .split(',')
            .map(|word| format!(" {} ", word.trim().to_ascii_lowercase()));
        joins.extend(spaced.filter(|join| !join.trim().is_empty()));
    }
    // Every place a join could fall, overlapping ones included: in
    // "10 in in cm" the second "in" joins.
    let mut splits = Vec::new();
    for join in &joins {
        for at in 0..lower.len() {
            if !lower.is_char_boundary(at) || !lower[at..].starts_with(join.as_str()) {
                continue;
            }
            let (left, right) = (&text[..at], text[at + join.len()..].trim());
            if let Some((value, from)) = read_number_prefix(left, comma_decimal) {
                if !from.trim().is_empty() && !right.is_empty() {
                    let join = text[at..at + join.len()].trim();
                    splits.push(Split {
                        value,
                        from: from.trim(),
                        to: right,
                        join,
                    });
                }
            }
        }
    }
    if splits.is_empty() {
        return None;
    }
    let names = unit_names(catalog);
    for split in splits {
        match (named(&names, split.from), named(&names, split.to)) {
            (Named::Several, _) | (_, Named::Several) => return None,
            (Named::One(from), Named::One(to)) => return convert(&split, from, to, catalog),
            _ => {}
        }
    }
    None
}

/// The conversion `split` asks for from `from` to `to`, worded, when both
/// measure the same kind.
fn convert(split: &Split<'_>, from: &Unit, to: &Unit, catalog: &Catalog) -> Option<Answer> {
    if from.category() != to.category() {
        return None;
    }
    let result = to.value_of(from.base_of(split.value));
    if !result.is_finite() {
        return None;
    }
    let symbol = |unit: &Unit| {
        catalog
            .text(unit.line())
            .split('|')
            .next()
            .unwrap_or_default()
            .trim()
    };
    // The units and an arrow or a word echo as typed; an equals sign as the
    // language's word, so the echo's own "=" is never doubled.
    let join = match split.join {
        "=" => catalog.text(INTO).split(',').next().unwrap_or_default().trim(),
        join => join,
    };
    let typed = number_text(split.value, catalog);
    let expression = format!("{typed} {} {join} {}", split.from, split.to);
    let echo = if to.category() == Category::Data {
        let note = match (from.is_binary(), to.is_binary()) {
            (false, false) => DECIMAL_UNITS,
            (true, true) => BINARY_UNITS,
            _ => MIXED_UNITS,
        };
        catalog.fill(ECHO_NOTE, [&expression, catalog.text(note)])
    } else {
        catalog.fill(ECHO, [&expression])
    };
    Some(Answer {
        echo,
        value: format!("{}\u{a0}{}", shown_number(result, catalog), symbol(to)),
        swatch: None,
    })
}

/// Every unit name of the active language and of English, with the unit it
/// names.
fn unit_names(catalog: &Catalog) -> Vec<Name> {
    let mut names: Vec<Name> = Vec::new();
    for language in [catalog, Catalog::english()] {
        for (unit, line) in UNITS.iter().enumerate().map(|(index, unit)| (index, unit.line())) {
            let Some((_, typed)) = language.text(line).split_once('|') else {
                continue;
            };
            for written in typed.split(',') {
                let (text, exact) = match written.trim().strip_prefix('=') {
                    Some(exact) => (spaced(exact), true),
                    None => (normalized(written), false),
                };
                let known = names
                    .iter()
                    .any(|name| name.text == text && name.unit == unit && name.exact == exact);
                if !text.is_empty() && !known {
                    names.push(Name { text, unit, exact });
                }
            }
        }
    }
    names
}

/// What `typed` names among `names`: as written for an exact name, folded
/// for any other.
fn named(names: &[Name], typed: &str) -> Named {
    let as_written = spaced(typed);
    let folded = normalized(typed);
    let mut units: Vec<usize> = names
        .iter()
        .filter(|name| {
            if name.exact {
                name.text == as_written
            } else {
                name.text == folded
            }
        })
        .map(|name| name.unit)
        .collect();
    units.sort_unstable();
    units.dedup();
    match units.as_slice() {
        [] => Named::Nothing,
        [unit] => Named::One(&UNITS[*unit]),
        _ => Named::Several,
    }
}

/// `text` with the squared and cubed signs as digits, a degree sign joined
/// to its letter, and spaces single; case and accents kept.
fn spaced(text: &str) -> String {
    let joined = text
        .replace('\u{b2}', "2")
        .replace('\u{b3}', "3")
        .replace('\u{a0}', " ")
        .replace("\u{b0} ", "\u{b0}");
    joined.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `text` as most names are compared: spaced, then case and accents folded.
pub(super) fn normalized(text: &str) -> String {
    spaced(&folded_text(&spaced(text)))
}

/// `value` to six significant figures in `catalog`'s numbers, as a power of
/// ten when it is too large or too small to show plainly.
pub(super) fn shown_number(value: f64, catalog: &Catalog) -> String {
    match significant(value) {
        Figures::Plain(text) => catalog.decimal_text(&text),
        Figures::Power { mantissa, exponent } => catalog.fill(
            POWER,
            [&catalog.decimal_text(&mantissa), &exponent.to_string()],
        ),
    }
}

/// A value to six significant figures.
#[derive(Debug, PartialEq)]
pub(super) enum Figures {
    Plain(String),
    Power { mantissa: String, exponent: i32 },
}

/// `value` to six significant figures, trailing zeros cut: plainly from a
/// millionth up to a million billion, as a mantissa and a power of ten past
/// that.
pub(super) fn significant(value: f64) -> Figures {
    if value == 0.0 {
        return Figures::Plain("0".to_owned());
    }
    let magnitude = value.abs().log10().floor() as i32;
    if (-6..15).contains(&magnitude) {
        let decimals = (SIGNIFICANT - 1 - magnitude).clamp(0, 12) as usize;
        return Figures::Plain(trimmed(format!("{value:.decimals$}")));
    }
    let mut exponent = magnitude;
    let mut mantissa = value / 10f64.powi(exponent);
    // Rounding may carry the mantissa to ten.
    if mantissa.abs() >= 9.999_995 {
        mantissa /= 10.0;
        exponent += 1;
    }
    let decimals = (SIGNIFICANT - 1) as usize;
    Figures::Power {
        mantissa: trimmed(format!("{mantissa:.decimals$}")),
        exponent,
    }
}

/// A decimal number's trailing zeros and point cut, and no negative zero.
fn trimmed(text: String) -> String {
    let cut = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        &text
    };
    match cut {
        "-0" => "0".to_owned(),
        cut => cut.to_owned(),
    }
}
