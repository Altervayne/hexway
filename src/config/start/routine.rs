//! Routines and their steps. A routine is used only whole: one step that is
//! faulty, a duplicate, badly named, of an unknown kind or invalid makes the
//! whole routine not used, never one step shorter. Placement and window-wait
//! keys are read and checked; they decide where windows go, not what runs, so
//! a bad one is reported and dropped without touching the routine.

// -- Crate Imports --
use super::StartRecordSink;
use super::executable::{
    RUN_KEYS, Verdict, argument_number, check_action, check_command_reference, check_open_target,
    check_repeated_keys, check_run, required,
};
use super::icon::{ICON_KEYS, check_icon_keys};
use super::layout_records::read_order;
use super::names::RecordName;
use super::problem::StartProblem;
use super::target::TileTarget;
use crate::config::ini::IniSection;
use crate::config::values::{non_empty_value, read_value};

// ###########
// # Records #
// ###########

/// A routine as written: its name, and whether it can run at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutineRecord {
    pub id: String,
    pub name: String,
    pub step_count: usize,
    pub usable: bool,
}

/// A step's verdict, kept until its routine is known.
pub(in crate::config) struct StepRecord {
    pub(in crate::config) routine: String,
    pub(in crate::config) id: String,
    /// The command a `command` step names, checked once every command is read.
    pub(in crate::config) command: Option<String>,
    pub(in crate::config) verdict: Verdict,
    pub(in crate::config) line_number: usize,
}

const ROUTINE_KEYS: [&str; 2] = ["name", "finish_on"];
const STEP_KEYS: [&str; 6] = [
    "order",
    "kind",
    "target",
    "action",
    "milliseconds",
    "on_failure",
];
const PLACEMENT_KEYS: [&str; 13] = [
    "timeout_ms",
    "wait",
    "if_open",
    "screen",
    "zone",
    "rect",
    "state",
    "match_process",
    "match_process_path",
    "match_aumid",
    "match_class",
    "match_explorer_folder",
    "title_rule",
];

/// Read a routine's own keys. Its steps decide whether it is used.
pub(in crate::config) fn read_routine(
    section: &IniSection,
    name: &RecordName,
    sink: &mut StartRecordSink<'_>,
) -> RoutineRecord {
    let known: Vec<&str> = ROUTINE_KEYS
        .iter()
        .chain(ICON_KEYS.iter())
        .copied()
        .collect();
    for entry in section.entries() {
        if !known.iter().any(|key| entry.key.eq_ignore_ascii_case(key)) {
            sink.unknown_key(section, entry);
        }
    }
    check_icon_keys(section, sink.diagnostics);
    RoutineRecord {
        id: name.id.clone(),
        name: non_empty_value(section, "name").unwrap_or_else(|| "Routine".to_owned()),
        step_count: 0,
        usable: true,
    }
}

/// Read one step.
pub(in crate::config) fn read_step(
    section: &IniSection,
    name: &RecordName,
    sink: &mut StartRecordSink<'_>,
) -> StepRecord {
    let known: Vec<&str> = STEP_KEYS
        .iter()
        .chain(RUN_KEYS.iter())
        .chain(PLACEMENT_KEYS.iter())
        .chain(["title"].iter())
        .copied()
        .collect();
    for entry in section.entries() {
        let known_key = known.iter().any(|key| entry.key.eq_ignore_ascii_case(key));
        if !known_key && argument_number(&entry.key).is_none() {
            sink.unknown_key(section, entry);
        }
    }
    read_order(section, sink);
    check_soft_keys(section, sink);
    let mut command = None;
    let verdict = check_step(section, &mut command);
    StepRecord {
        routine: name.routine.clone().unwrap_or_default(),
        id: name.id.clone(),
        command,
        verdict,
        line_number: section.line_number,
    }
}

/// What makes a step unusable: a repeated key, or a kind whose required keys
/// are missing or unreadable.
fn check_step(section: &IniSection, command: &mut Option<String>) -> Verdict {
    check_repeated_keys(section)?;
    let kind = required(section, "kind")?;
    match kind.to_ascii_lowercase().as_str() {
        "open" => {
            let target = check_open_target(section, true)?;
            let has_arguments = section
                .entries()
                .iter()
                .any(|entry| argument_number(&entry.key).is_some());
            if has_arguments && !matches!(target, TileTarget::App(_)) {
                return Err(StartProblem::BadExecutableValue {
                    key: "argument".to_owned(),
                });
            }
            Ok(())
        }
        "run" => check_run(section).map(|_| ()),
        "action" => check_action(section).map(|_| ()),
        "command" => {
            *command = Some(check_command_reference(section)?);
            Ok(())
        }
        "wait" => {
            let waits_for_window = non_empty_value(section, "wait")
                .is_some_and(|wait| wait.eq_ignore_ascii_case("window"));
            match non_empty_value(section, "milliseconds") {
                None if waits_for_window => Ok(()),
                Some(value) if value.parse::<u32>().is_ok_and(|ms| ms <= 60_000) => Ok(()),
                _ => Err(StartProblem::BadExecutableValue {
                    key: "milliseconds".to_owned(),
                }),
            }
        }
        _ => Err(StartProblem::BadExecutableValue {
            key: "kind".to_owned(),
        }),
    }
}

/// The keys whose bad value falls back without touching the routine:
/// `on_failure`, `timeout_ms`, and the placement shape.
fn check_soft_keys(section: &IniSection, sink: &mut StartRecordSink<'_>) {
    let tokens = |allowed: &'static [&'static str], expected: &'static str| {
        move |value: &str| -> Result<(), &'static str> {
            allowed
                .iter()
                .any(|token| value.eq_ignore_ascii_case(token))
                .then_some(())
                .ok_or(expected)
        }
    };
    let diagnostics = &mut *sink.diagnostics;
    read_value(
        section,
        "on_failure",
        tokens(&["ask", "skip", "stop"], "ask, skip, or stop"),
        "ask",
        diagnostics,
    );
    read_value(
        section,
        "wait",
        tokens(&["none", "window"], "none or window"),
        "the kind's default",
        diagnostics,
    );
    read_value(
        section,
        "if_open",
        tokens(&["use", "another", "skip"], "use, another, or skip"),
        "use",
        diagnostics,
    );
    read_value(
        section,
        "state",
        tokens(
            &["normal", "maximized", "minimized"],
            "normal, maximized, or minimized",
        ),
        "normal",
        diagnostics,
    );
    read_value(
        section,
        "title_rule",
        tokens(
            &["any", "contains", "starts_with", "exactly"],
            "any, contains, starts_with, or exactly",
        ),
        "any",
        diagnostics,
    );
    read_value(
        section,
        "zone",
        tokens(&ZONES, "a zone such as left_half or maximized"),
        "no placement",
        diagnostics,
    );
    read_value(section, "screen", parse_screen, "main", diagnostics);
    read_value(section, "rect", parse_rect, "no placement", diagnostics);
    if let Some((timeout, entry)) = read_value(
        section,
        "timeout_ms",
        |value| {
            value
                .parse::<u32>()
                .map_err(|_| "a whole number of milliseconds")
        },
        "the default",
        diagnostics,
    ) {
        crate::config::values::clamp_reported(section, entry, timeout, 5_000, 120_000, diagnostics);
    }
}

const ZONES: [&str; 15] = [
    "left_half",
    "right_half",
    "top_half",
    "bottom_half",
    "left_third",
    "center_third",
    "right_third",
    "left_two_thirds",
    "right_two_thirds",
    "top_left",
    "top_right",
    "bottom_left",
    "bottom_right",
    "maximized",
    "centered",
];

fn parse_screen(value: &str) -> Result<(), &'static str> {
    let valid = value.eq_ignore_ascii_case("main")
        || value.eq_ignore_ascii_case("active")
        || value
            .get(..7)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("screen."));
    valid.then_some(()).ok_or("main, active, or screen.<id>")
}

/// Four fractions of the work area: left, top, width, height.
fn parse_rect(value: &str) -> Result<(), &'static str> {
    const EXPECTED: &str = "left, top, width, height as fractions of the screen";
    let numbers: Vec<f32> = value
        .split(',')
        .map(|part| part.trim().parse::<f32>())
        .collect::<Result<_, _>>()
        .map_err(|_| EXPECTED)?;
    let [left, top, width, height] = numbers[..] else {
        return Err(EXPECTED);
    };
    let fractions = [left, top, width, height]
        .iter()
        .all(|number| (0.0..=1.0).contains(number));
    let fits = width >= 0.02 && height >= 0.02 && left + width <= 1.0 && top + height <= 1.0;
    (fractions && fits).then_some(()).ok_or(EXPECTED)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{parse_rect, parse_screen};

    #[test]
    fn a_rect_must_fit_the_screen() {
        assert!(parse_rect("0.5, 0, 0.5, 1").is_ok());
        assert!(parse_rect("0.6, 0, 0.5, 1").is_err());
        assert!(parse_rect("0, 0, 0.01, 1").is_err());
        assert!(parse_rect("0, 0, 1").is_err());
        assert!(parse_screen("screen.abc").is_ok());
        assert!(parse_screen("left").is_err());
    }
}
