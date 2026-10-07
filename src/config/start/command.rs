//! Quick commands and hidden apps as `settings.ini` writes them. A command is
//! one of four kinds (open, run, action, search); a key of another kind is
//! reported and kept. What a command runs is read here so a broken one is
//! never offered; running it is the runner's.

// -- Crate Imports --
use super::StartRecordSink;
use super::executable::{
    RUN_KEYS, argument_number, check_action, check_open_target, check_repeated_keys, check_run,
    required,
};
use super::icon::{ICON_KEYS, check_icon_keys};
use super::names::RecordName;
use super::problem::StartProblem;
use super::target::TileTarget;
use crate::config::ini::IniSection;
use crate::config::values::non_empty_value;

/// A usable quick command: its name and a line that says what it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandRecord {
    pub id: String,
    pub name: String,
    pub description: String,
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
        Ok((derived_name, description)) => Some(CommandRecord {
            id: name.id.clone(),
            name: non_empty_value(section, "name").unwrap_or(derived_name),
            description,
        }),
        Err(problem) => {
            sink.problem(section, problem);
            None
        }
    }
}

/// The name a command takes when it has none, and its description, or why it
/// is not used.
fn describe_command(section: &IniSection) -> Result<(String, String), StartProblem> {
    check_repeated_keys(section)?;
    let kind = required(section, "kind")?;
    match kind.to_ascii_lowercase().as_str() {
        "open" => {
            let (name, shown) = match check_open_target(section, false)? {
                TileTarget::Url(url) => (url_host(&url), url),
                TileTarget::Path(path) => (last_part(&path), path),
                _ => {
                    return Err(StartProblem::BadExecutableValue {
                        key: "target".to_owned(),
                    });
                }
            };
            Ok((name, format!("Opens {shown}")))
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
            let how = if hidden { "Runs hidden" } else { "Runs" };
            Ok((last_part(&program), format!("{how}: {line}")))
        }
        "action" => {
            let action = check_action(section)?;
            Ok((action, "Hexway action".to_owned()))
        }
        "search" => {
            let query = required(section, "query")?;
            Ok((query.clone(), format!("Searches \"{query}\"")))
        }
        _ => Err(StartProblem::BadExecutableValue {
            key: "kind".to_owned(),
        }),
    }
}

fn report_unknown_command_keys(section: &IniSection, sink: &mut StartRecordSink<'_>) {
    const KEYS: [&str; 5] = ["kind", "name", "target", "action", "query"];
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
