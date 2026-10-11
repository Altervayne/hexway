//! Routines and their steps. A routine is used only whole: one step that is
//! faulty, a duplicate, badly named, of an unknown kind or invalid makes the
//! whole routine not used, never one step shorter. Placement and window-wait
//! keys are read and checked; they decide where windows go, not what runs, so
//! a bad one is reported and dropped without touching the routine. A step may
//! bring a hive forward, and may name the hive member it rebuilds.

// -- Crate Imports --
use super::StartRecordSink;
use super::executable::{
    RUN_KEYS, argument_number, check_action, check_argument_numbers, check_command_reference,
    check_open_target, check_repeated_keys, check_run, required,
};
use super::icon::{ICON_KEYS, check_icon_keys};
use super::layout_records::read_order;
use super::names::{RecordName, is_id, parse_member};
use super::problem::StartProblem;
use super::runnable::{RoutineStep, Runnable, StepRun, arguments_of, run_of, step_of};
use super::step_placement::check_soft_keys;
use super::step_window::{WindowKeys, ignore_key, read_window_keys};
use super::target::TileTarget;
use crate::config::ini::IniSection;
use crate::config::trust::{canonical_text, resolved_step_text};
use crate::config::values::{non_empty_value, read_value};

// ###########
// # Records #
// ###########

/// A routine as written: its name, whether it can run at all, its steps in
/// the order they run, and the fingerprint its trust is checked against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutineRecord {
    pub id: String,
    /// Its own name; empty for a routine with none, which shows the name
    /// Hexway words for it.
    pub name: String,
    pub step_count: usize,
    pub usable: bool,
    pub steps: Vec<RoutineStep>,
    pub fingerprint: String,
    /// The step whose window comes forward when the run ends, by id; `None`
    /// for the last step that found a window.
    pub finish_on: Option<String>,
    /// The chord that runs it from anywhere; not part of what it runs, so not
    /// of its fingerprint.
    pub hotkey: super::hotkey::HotkeySetting,
    /// Its own canonical text, which its steps' join for the fingerprint.
    pub(in crate::config) canonical: String,
    pub(in crate::config) line_number: usize,
}

/// A step's verdict and what it runs, kept until its routine is known.
pub(in crate::config) struct StepRecord {
    pub(in crate::config) routine: String,
    pub(in crate::config) id: String,
    /// The command a `command` step names, checked once every command is read.
    pub(in crate::config) command: Option<String>,
    pub(in crate::config) verdict: Result<RoutineStep, StartProblem>,
    pub(in crate::config) order: Option<u32>,
    pub(in crate::config) canonical: String,
    pub(in crate::config) line_number: usize,
}

const ROUTINE_KEYS: [&str; 4] = ["name", "finish_on", "hotkey", "origin"];
const STEP_KEYS: [&str; 7] = [
    "order",
    "kind",
    "target",
    "action",
    "milliseconds",
    "on_failure",
    "member",
];
pub(in crate::config) const PLACEMENT_KEYS: [&str; 14] = [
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
    "title",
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
        name: non_empty_value(section, "name").unwrap_or_default(),
        step_count: 0,
        usable: true,
        steps: Vec::new(),
        fingerprint: String::new(),
        finish_on: non_empty_value(section, "finish_on").map(|step| step.to_ascii_lowercase()),
        hotkey: read_value(
            section,
            "hotkey",
            super::hotkey::HotkeySetting::parse,
            "none",
            sink.diagnostics,
        )
        .map_or(super::hotkey::HotkeySetting::Off, |(hotkey, _)| hotkey),
        canonical: canonical_text("routine", section),
        line_number: section.line_number,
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
        .copied()
        .collect();
    for entry in section.entries() {
        let known_key = known.iter().any(|key| entry.key.eq_ignore_ascii_case(key));
        if !known_key && argument_number(&entry.key).is_none() {
            sink.unknown_key(section, entry);
        }
    }
    let order = read_order(section, sink);
    check_soft_keys(section, sink);
    read_value(
        section,
        "member",
        parse_member,
        "no member",
        sink.diagnostics,
    );
    let mut window = read_window_keys(section, sink);
    let mut command = None;
    let verdict = check_step(section, &mut command);
    if let Ok(StepRun::Hive(_)) = verdict {
        let window_keys = PLACEMENT_KEYS.iter().filter(|key| **key != "timeout_ms");
        for key in window_keys.chain(["member"].iter()) {
            ignore_key(
                section,
                key,
                "a hive step brings its hive forward as it is",
                sink,
            );
        }
        window = WindowKeys {
            wait: Some(false),
            ..WindowKeys::default()
        };
    }
    let verdict = verdict.map(|run| {
        let mut step = step_of(section, &name.id, run, window);
        if matches!(step.run, StepRun::Hive(_)) {
            step.member = None;
        }
        step
    });
    let mut canonical = canonical_text("routine_step", section);
    if let Ok(step) = &verdict {
        canonical.push_str(&resolved_step_text(&step.run));
    }
    StepRecord {
        routine: name.routine.clone().unwrap_or_default(),
        id: name.id.clone(),
        command,
        verdict,
        order,
        canonical,
        line_number: section.line_number,
    }
}

/// What a step runs, or what makes it unusable: a repeated key, or a kind
/// whose required keys are missing or unreadable.
fn check_step(section: &IniSection, command: &mut Option<String>) -> Result<StepRun, StartProblem> {
    check_repeated_keys(section)?;
    check_argument_numbers(section)?;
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
            let arguments = arguments_of(section);
            Ok(StepRun::Do(Runnable::Open { target, arguments }))
        }
        "run" => check_run(section).map(|program| StepRun::Do(run_of(section, program))),
        "action" => check_action(section).map(|action| StepRun::Do(Runnable::Action(action))),
        "command" => {
            let id = check_command_reference(section)?;
            *command = Some(id.clone());
            Ok(StepRun::Command(id))
        }
        "hive" => {
            let target = required(section, "target")?;
            match target.split_once('.') {
                Some((class, id)) if class.eq_ignore_ascii_case("hive") && is_id(id) => {
                    Ok(StepRun::Hive(id.to_ascii_lowercase()))
                }
                _ => Err(StartProblem::BadExecutableValue {
                    key: "target".to_owned(),
                }),
            }
        }
        "wait" => {
            let waits_for_window = non_empty_value(section, "wait")
                .is_some_and(|wait| wait.eq_ignore_ascii_case("window"));
            let milliseconds = non_empty_value(section, "milliseconds");
            match milliseconds.map(|value| value.parse::<u32>()) {
                None if waits_for_window => Ok(StepRun::Wait(0)),
                Some(Ok(milliseconds)) if milliseconds <= 60_000 => Ok(StepRun::Wait(milliseconds)),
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
