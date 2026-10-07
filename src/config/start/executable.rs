//! The checks every record that runs something shares. An executable value
//! that cannot be read makes the record not used, never a default: Hexway does
//! not guess what to run. A key set twice makes it not used too, since two
//! `argument.2` lines cannot both be meant.

// -- Crate Imports --
use super::names::StartClass;
use super::names::parse_reference;
use super::problem::StartProblem;
use super::target::TileTarget;
use crate::config::ini::IniSection;
use crate::config::values::{non_empty_value, parse_bool};

/// The keys of a run, beside `argument.N`.
pub(in crate::config) const RUN_KEYS: [&str; 5] =
    ["program", "folder", "window", "elevated", "ask_first"];

/// The first reason a record that runs something is not used, if any.
pub(in crate::config) type Verdict = Result<(), StartProblem>;

/// A key set twice in the section.
pub(in crate::config) fn check_repeated_keys(section: &IniSection) -> Verdict {
    match section.repeated_keys().first() {
        Some(key) => Err(StartProblem::RepeatedKey { key: key.clone() }),
        None => Ok(()),
    }
}

/// A required key's value.
pub(in crate::config) fn required(
    section: &IniSection,
    key: &'static str,
) -> Result<String, StartProblem> {
    non_empty_value(section, key).ok_or(StartProblem::MissingKey { key })
}

/// A value that must parse when present.
fn optional<Value>(
    section: &IniSection,
    key: &str,
    parse: impl Fn(&str) -> Option<Value>,
) -> Result<Option<Value>, StartProblem> {
    match non_empty_value(section, key) {
        None => Ok(None),
        Some(value) => parse(&value)
            .map(Some)
            .ok_or_else(|| StartProblem::BadExecutableValue {
                key: key.to_owned(),
            }),
    }
}

/// Check a run's keys: a program, numbered arguments with no two of one
/// number, and readable `window`, `elevated` and `ask_first` values. Returns
/// the program.
pub(in crate::config) fn check_run(section: &IniSection) -> Result<String, StartProblem> {
    let program = required(section, "program")?;
    check_argument_numbers(section)?;
    optional(section, "window", |value| {
        ["normal", "terminal", "hidden"]
            .iter()
            .any(|token| value.eq_ignore_ascii_case(token))
            .then_some(())
    })?;
    optional(section, "elevated", |value| parse_bool(value).ok())?;
    optional(section, "ask_first", |value| parse_bool(value).ok())?;
    Ok(program)
}

/// Every `argument.N` names a positive number no other argument names:
/// `argument.2` beside `argument.02` could run in either order, so neither is
/// guessed.
pub(in crate::config) fn check_argument_numbers(section: &IniSection) -> Verdict {
    let mut numbers: Vec<u32> = Vec::new();
    for entry in section.entries() {
        let Some(number_text) = argument_number(&entry.key) else {
            continue;
        };
        match number_text.parse::<u32>() {
            Ok(number) if number > 0 && !numbers.contains(&number) => numbers.push(number),
            _ => {
                return Err(StartProblem::BadExecutableValue {
                    key: entry.key.clone(),
                });
            }
        }
    }
    Ok(())
}

/// The number text of an `argument.N` key.
pub(in crate::config) fn argument_number(key: &str) -> Option<&str> {
    key.get(..9)
        .filter(|prefix| prefix.eq_ignore_ascii_case("argument."))
        .and_then(|_| key.get(9..))
}

/// A Hexway action token: `[a-z0-9_]+`.
pub(in crate::config) fn check_action(section: &IniSection) -> Result<String, StartProblem> {
    let action = required(section, "action")?;
    let valid = action
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_');
    if valid {
        Ok(action)
    } else {
        Err(StartProblem::BadExecutableValue {
            key: "action".to_owned(),
        })
    }
}

/// An open's target: `path:` or `url:`, plus `app:` where `allow_app`.
pub(in crate::config) fn check_open_target(
    section: &IniSection,
    allow_app: bool,
) -> Result<TileTarget, StartProblem> {
    let value = required(section, "target")?;
    match TileTarget::parse(&value) {
        Ok(target @ (TileTarget::Path(_) | TileTarget::Url(_))) => Ok(target),
        Ok(target @ TileTarget::App(_)) if allow_app => Ok(target),
        _ => Err(StartProblem::BadExecutableValue {
            key: "target".to_owned(),
        }),
    }
}

/// A step's `command.<id>` target.
pub(in crate::config) fn check_command_reference(
    section: &IniSection,
) -> Result<String, StartProblem> {
    let value = required(section, "target")?;
    parse_reference(&value, StartClass::Command).ok_or(StartProblem::BadExecutableValue {
        key: "target".to_owned(),
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::argument_number;

    #[test]
    fn argument_keys_carry_their_number() {
        assert_eq!(argument_number("argument.2"), Some("2"));
        assert_eq!(argument_number("ARGUMENT.01"), Some("01"));
        assert_eq!(argument_number("arguments"), None);
        assert_eq!(argument_number("program"), None);
    }
}
