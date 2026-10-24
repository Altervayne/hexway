//! Quick commands and hidden apps as `settings.ini` writes them. A command is
//! one of four kinds (open, run, action, search); a key of another kind is
//! reported and kept. What a command runs is read here so a broken one is
//! never offered; running it is the runner's.

// -- Crate Imports --
use super::StartRecordSink;
use super::executable::{
    RUN_KEYS, argument_number, check_action, check_argument_numbers, check_open_target,
    check_repeated_keys, check_run, required,
};
use super::icon::{ICON_KEYS, check_icon_keys};
use super::names::RecordName;
use super::problem::StartProblem;
use super::runnable::{Runnable, flag, run_of};
use super::target::TileTarget;
use crate::config::ini::IniSection;
use crate::config::trust::{canonical_text, fingerprint_of, resolved_text};
use crate::config::values::non_empty_value;

/// What a quick command's one line says it does, as values: Start words it in
/// the language active then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandLine {
    /// The path or URL it opens.
    Opens(String),
    /// The program and its arguments as written, run hidden or not.
    Runs {
        hidden: bool,
        line: String,
    },
    Action,
    /// What it types into Start's search.
    Searches(String),
}

/// A usable quick command: its name, a line that says what it does, what it
/// runs, and the fingerprint its trust is checked against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandRecord {
    pub id: String,
    pub name: String,
    pub line: CommandLine,
    pub run: Runnable,
    /// It asks every time before it runs.
    pub ask_first: bool,
    pub fingerprint: String,
}

/// Read one command, or `None` when it is not used.
pub(in crate::config) fn read_command(
    section: &IniSection,
    name: &RecordName,
    sink: &mut StartRecordSink<'_>,
) -> Option<CommandRecord> {
    report_unknown_command_keys(section, sink);
    check_icon_keys(section, sink.diagnostics);
    match describe_command(section) {
        Ok((derived_name, line, run)) => Some(CommandRecord {
            id: name.id.clone(),
            name: non_empty_value(section, "name").unwrap_or(derived_name),
            line,
            fingerprint: fingerprint_of(&[canonical_text("command", section), resolved_text(&run)]),
            run,
            ask_first: flag(section, "ask_first"),
        }),
        Err(problem) => {
            sink.problem(section, problem);
            None
        }
    }
}

/// The name a command takes when it has none, its description and what it
/// runs, or why it is not used.
fn describe_command(section: &IniSection) -> Result<(String, CommandLine, Runnable), StartProblem> {
    check_repeated_keys(section)?;
    check_argument_numbers(section)?;
    let kind = required(section, "kind")?;
    match kind.to_ascii_lowercase().as_str() {
        "open" => {
            let target = check_open_target(section, true)?;
            let (name, shown) = match &target {
                TileTarget::Url(url) => (url_host(url), url.clone()),
                TileTarget::Path(path) => (last_part(path), path.clone()),
                TileTarget::App(app) => (last_part(app), app.clone()),
                _ => {
                    return Err(StartProblem::BadExecutableValue {
                        key: "target".to_owned(),
                    });
                }
            };
            let run = Runnable::Open {
                target,
                arguments: Vec::new(),
            };
            Ok((name, CommandLine::Opens(shown), run))
        }
        "run" => {
            let program = check_run(section)?;
            let mut line = program.clone();
            for entry in section.entries() {
                if argument_number(&entry.key).is_some() {
                    line.push(' ');
                    line.push_str(&entry.value);
                }
            }
            let hidden = non_empty_value(section, "window")
                .is_some_and(|window| window.eq_ignore_ascii_case("hidden"));
            let name = last_part(&program);
            Ok((
                name,
                CommandLine::Runs { hidden, line },
                run_of(section, program),
            ))
        }
        "action" => {
            let action = check_action(section)?;
            Ok((
                action.clone(),
                CommandLine::Action,
                Runnable::Action(action),
            ))
        }
        "search" => {
            let query = required(section, "query")?;
            Ok((
                query.clone(),
                CommandLine::Searches(query.clone()),
                Runnable::Search(query),
            ))
        }
        _ => Err(StartProblem::BadExecutableValue {
            key: "kind".to_owned(),
        }),
    }
}

fn report_unknown_command_keys(section: &IniSection, sink: &mut StartRecordSink<'_>) {
    const KEYS: [&str; 6] = ["kind", "name", "target", "action", "query", "origin"];
    let known: Vec<&str> = KEYS
        .iter()
        .chain(RUN_KEYS.iter())
        .chain(ICON_KEYS.iter())
        .copied()
        .collect();
    let unknown: Vec<_> = section
        .entries()
        .iter()
        .filter(|entry| argument_number(&entry.key).is_none())
        .filter(|entry| !known.iter().any(|key| entry.key.eq_ignore_ascii_case(key)))
        .collect();
    for entry in unknown {
        sink.unknown_key(section, entry);
    }
}

/// The last part of a path or program: `C:\Dev\hexway` gives `hexway`.
pub(in crate::config) fn last_part(path: &str) -> String {
    path.trim_end_matches(['\\', '/'])
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(path)
        .to_owned()
}

/// A URL's host: `https://example.com/a` gives `example.com`.
pub(in crate::config) fn url_host(url: &str) -> String {
    let after_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or(after_scheme)
        .to_owned()
}

// ##############
// # Hidden app #
// ##############

/// Check a hidden app: it names an `app:` target, which All apps leaves out.
pub(in crate::config) fn check_hidden_app(section: &IniSection, sink: &mut StartRecordSink<'_>) {
    for entry in section.entries() {
        if !entry.key.eq_ignore_ascii_case("target") {
            sink.unknown_key(section, entry);
        }
    }
    let usable = non_empty_value(section, "target")
        .is_some_and(|value| matches!(TileTarget::parse(&value), Ok(TileTarget::App(_))));
    if !usable {
        sink.problem(section, StartProblem::MissingKey { key: "target" });
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{last_part, url_host};

    #[test]
    fn derived_names_come_from_the_path_and_the_host() {
        assert_eq!(last_part(r"%USERPROFILE%\Dev\hexway\"), "hexway");
        assert_eq!(last_part("cargo"), "cargo");
        assert_eq!(url_host("https://example.com/a?b"), "example.com");
        assert_eq!(url_host("example.com"), "example.com");
    }
}
