//! Typed values read from INI entries. Each parser names what a valid value
//! looks like, so a value that does not parse is reported with that expectation
//! and the fallback the mapping uses instead. A blank value counts as absent and
//! is never reported.

// -- Std Imports --
use std::fmt::Display;

// -- Crate Imports --
use super::diagnostic::{Diagnostic, DiagnosticKind};
use super::docking::DockEdge;
use super::ini::{IniEntry, IniSection};

// ##########
// # Values #
// ##########

// What a message says a broken value should have been.
const EXPECTED_WHOLE_NUMBER: &str = "a whole number, 0 or more";
const EXPECTED_NUMBER: &str = "a number";
const EXPECTED_FINITE_NUMBER: &str = "a finite number";
const EXPECTED_MILLISECONDS: &str = "a whole number of milliseconds";
const EXPECTED_EDGE: &str = "top, bottom, left, or right";
const EXPECTED_BOOLEAN: &str = "true, false, yes, no, on, off, 1, or 0";

const TRUE_WORDS: [&str; 4] = ["true", "yes", "on", "1"];
const FALSE_WORDS: [&str; 4] = ["false", "no", "off", "0"];

/// A key's parsed value with its entry, or `None` when the key is absent, blank,
/// or unparseable. Blank counts as absent and is not reported; an unparseable
/// value is reported with the fallback the caller uses.
pub(super) fn read_value<'section, Value>(
    section: &'section IniSection,
    key: &str,
    parse: impl Fn(&str) -> Result<Value, &'static str>,
    fallback: impl Display,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<(Value, &'section IniEntry)> {
    let entry = section.entry(key).filter(|entry| !entry.value.is_empty())?;
    match parse(&entry.value) {
        Ok(value) => Some((value, entry)),
        Err(expected) => {
            diagnostics.push(Diagnostic::new(
                entry.line_number,
                DiagnosticKind::InvalidValue {
                    section: section.name.clone(),
                    key: entry.key.clone(),
                    value: entry.value.clone(),
                    expected,
                    used: fallback.to_string(),
                },
            ));
            None
        }
    }
}

/// Clamp a value into its range, reporting it when it was outside.
pub(super) fn clamp_reported<Number: PartialOrd + Display + Copy>(
    section: &IniSection,
    entry: &IniEntry,
    value: Number,
    minimum: Number,
    maximum: Number,
    diagnostics: &mut Vec<Diagnostic>,
) -> Number {
    let clamped = if value < minimum {
        minimum
    } else if value > maximum {
        maximum
    } else {
        return value;
    };
    diagnostics.push(Diagnostic::new(
        entry.line_number,
        DiagnosticKind::ValueOutOfRange {
            section: section.name.clone(),
            key: entry.key.clone(),
            value: entry.value.clone(),
            minimum: minimum.to_string(),
            maximum: maximum.to_string(),
            used: clamped.to_string(),
        },
    ));
    clamped
}

/// Report every key a section does not know.
pub(super) fn report_unknown_keys(
    section: &IniSection,
    known_keys: &[&str],
    diagnostics: &mut Vec<Diagnostic>,
) {
    for entry in section.entries() {
        if !known_keys
            .iter()
            .any(|known_key| entry.key.eq_ignore_ascii_case(known_key))
        {
            diagnostics.push(Diagnostic::new(
                entry.line_number,
                DiagnosticKind::UnknownKey {
                    section: section.name.clone(),
                    key: entry.key.clone(),
                },
            ));
        }
    }
}

/// A section's value for a key, but only when it is present and non-blank.
pub(super) fn non_empty_value(section: &IniSection, key: &str) -> Option<String> {
    section
        .entry(key)
        .map(|entry| entry.value.as_str())
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// A whole number clamped into `(minimum, maximum)`; a value that is not one
/// reads as absent, reported with `default`.
pub(super) fn read_whole(
    section: &IniSection,
    key: &str,
    (minimum, maximum): (u32, u32),
    default: u32,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<u32> {
    let parse = |value: &str| value.parse::<u32>().map_err(|_| EXPECTED_WHOLE_NUMBER);
    let (value, entry) = read_value(section, key, parse, default, diagnostics)?;
    Some(clamp_reported(section, entry, value, minimum, maximum, diagnostics))
}

/// Parse a thickness, rejecting a non-finite number (`NaN`, `inf`) so it
/// degrades to the default rather than poisoning the clamp.
pub(super) fn parse_thickness(raw_value: &str) -> Result<f32, &'static str> {
    let parsed = raw_value.parse::<f32>().map_err(|_| EXPECTED_NUMBER)?;
    if parsed.is_finite() {
        Ok(parsed)
    } else {
        Err(EXPECTED_FINITE_NUMBER)
    }
}

/// Parse a whole number of milliseconds.
pub(super) fn parse_milliseconds(raw_value: &str) -> Result<u64, &'static str> {
    raw_value.parse::<u64>().map_err(|_| EXPECTED_MILLISECONDS)
}

/// Parse a dock edge name, case-insensitively.
pub(super) fn parse_edge(raw_value: &str) -> Result<DockEdge, &'static str> {
    match raw_value.to_ascii_lowercase().as_str() {
        "top" => Ok(DockEdge::Top),
        "bottom" => Ok(DockEdge::Bottom),
        "left" => Ok(DockEdge::Left),
        "right" => Ok(DockEdge::Right),
        _ => Err(EXPECTED_EDGE),
    }
}

/// An edge as the file spells it, for naming a fallback.
pub(super) fn edge_name(edge: DockEdge) -> &'static str {
    match edge {
        DockEdge::Top => "top",
        DockEdge::Bottom => "bottom",
        DockEdge::Left => "left",
        DockEdge::Right => "right",
    }
}

/// Parse a boolean, case-insensitively, from any of the usual INI spellings.
pub(super) fn parse_bool(raw_value: &str) -> Result<bool, &'static str> {
    let is_one_of = |words: &[&str]| {
        words
            .iter()
            .any(|word| raw_value.eq_ignore_ascii_case(word))
    };
    if is_one_of(&TRUE_WORDS) {
        Ok(true)
    } else if is_one_of(&FALSE_WORDS) {
        Ok(false)
    } else {
        Err(EXPECTED_BOOLEAN)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DockEdge, parse_bool, parse_edge};

    #[test]
    fn booleans_parse_every_spelling_in_any_case() {
        for spelling in ["true", "TRUE", "Yes", "on", "oN", "1"] {
            assert_eq!(parse_bool(spelling), Ok(true), "{spelling:?}");
        }
        for spelling in ["false", "False", "NO", "off", "OFF", "0"] {
            assert_eq!(parse_bool(spelling), Ok(false), "{spelling:?}");
        }
    }

    #[test]
    fn boolean_near_misses_are_rejected() {
        let near_misses = [
            "",
            "t",
            "f",
            "y",
            "n",
            "tru",
            "truee",
            "yess",
            "o",
            "onn",
            "of",
            "offf",
            "2",
            "-1",
            "01",
            "00",
            "1.0",
            "+1",
            "true false",
            "\u{FF11}",
            "tr\u{FC}e",
        ];
        for near_miss in near_misses {
            assert!(parse_bool(near_miss).is_err(), "{near_miss:?}");
        }
    }

    #[test]
    fn edges_parse_in_any_case() {
        let cases = [
            ("top", DockEdge::Top),
            ("BOTTOM", DockEdge::Bottom),
            ("Left", DockEdge::Left),
            ("rIGHT", DockEdge::Right),
        ];
        for (spelling, expected) in cases {
            assert_eq!(parse_edge(spelling), Ok(expected), "{spelling:?}");
        }
    }

    #[test]
    fn edge_near_misses_are_rejected() {
        let near_misses = [
            "",
            "to",
            "topp",
            "up",
            "down",
            "bottom-left",
            "lft",
            "rigth",
            "north",
            "1",
            // A Cyrillic o, which ASCII lowercasing leaves alone.
            "t\u{43E}p",
        ];
        for near_miss in near_misses {
            assert!(parse_edge(near_miss).is_err(), "{near_miss:?}");
        }
    }
}
