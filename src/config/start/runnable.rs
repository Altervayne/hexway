//! What a quick command or a routine step runs, typed, read from a record the
//! checks already passed. Arguments stay separate, in number order, and paths
//! keep their `%VAR%` as written: they are quoted and expanded at the launch
//! boundary, never here. A step also carries its window keys, which decide
//! which window is its own and where it goes, never what runs.

// -- Crate Imports --
use super::executable::argument_number;
use super::step_window::WindowKeys;
use super::target::TileTarget;
use crate::config::ini::IniSection;
use crate::config::values::{non_empty_value, parse_bool};

/// How long a step may take to start, by default and when elevated (the
/// administrator prompt waits on the person), and its bounds.
const DEFAULT_TIMEOUT_MILLISECONDS: u32 = 15_000;
const ELEVATED_TIMEOUT_MILLISECONDS: u32 = 60_000;
const TIMEOUT_RANGE: (u32, u32) = (5_000, 120_000);

/// The Hexway actions that cannot be undone: they always confirm first.
const DESTRUCTIVE_ACTIONS: [&str; 3] = ["sign_out", "restart", "shut_down"];

// ############
// # Runnable #
// ############

/// How a run's program shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunWindow {
    /// Through the shell, as a double-click opens it.
    Normal,
    /// In a console window of its own.
    Terminal,
    /// With no window, its exit code read.
    Hidden,
}

/// What a quick command or a step runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Runnable {
    /// An app, a path or a URL through the shell. Only an app takes
    /// arguments.
    Open {
        target: TileTarget,
        arguments: Vec<String>,
    },
    Run {
        program: String,
        arguments: Vec<String>,
        folder: Option<String>,
        window: RunWindow,
        elevated: bool,
    },
    /// A Hexway action, by its token.
    Action(String),
    /// Start, opened with the text typed in its search.
    Search(String),
}

impl Runnable {
    /// Whether running it needs the person's trust: it opens a path or a URL,
    /// or runs a program. An installed app, a search and Hexway's own actions
    /// do not.
    pub fn needs_trust(&self) -> bool {
        match self {
            Runnable::Open { target, .. } => {
                matches!(target, TileTarget::Path(_) | TileTarget::Url(_))
            }
            Runnable::Run { .. } => true,
            Runnable::Action(_) | Runnable::Search(_) => false,
        }
    }

    /// Whether it passes arguments: an app or a program started with them
    /// may be asked for something new, so it never just reuses a window.
    pub fn has_arguments(&self) -> bool {
        match self {
            Runnable::Open { arguments, .. } | Runnable::Run { arguments, .. } => {
                !arguments.is_empty()
            }
            Runnable::Action(_) | Runnable::Search(_) => false,
        }
    }

    /// Whether a window can come of running it at all.
    pub fn opens_window(&self) -> bool {
        match self {
            Runnable::Open { .. } => true,
            Runnable::Run { window, .. } => *window != RunWindow::Hidden,
            Runnable::Action(_) | Runnable::Search(_) => false,
        }
    }

    /// Whether a step running it waits for its window when `wait` is not
    /// written: an app or a path opened, a program run in sight.
    pub fn waits_for_window_by_default(&self) -> bool {
        match self {
            Runnable::Open { target, .. } => {
                matches!(target, TileTarget::App(_) | TileTarget::Path(_))
            }
            Runnable::Run { window, .. } => *window != RunWindow::Hidden,
            Runnable::Action(_) | Runnable::Search(_) => false,
        }
    }

    /// Whether it cannot be undone.
    pub fn is_destructive(&self) -> bool {
        matches!(self, Runnable::Action(action) if DESTRUCTIVE_ACTIONS.contains(&action.as_str()))
    }

    /// What it does, in full, as written: every argument, the folder, how it
    /// shows.
    pub fn describe(&self) -> String {
        match self {
            Runnable::Open { target, arguments } => {
                let shown = match target {
                    TileTarget::App(name) => format!("app {name}"),
                    TileTarget::Path(path) | TileTarget::Url(path) => path.clone(),
                    other => other.to_text(),
                };
                let mut line = format!("Opens {shown}");
                for argument in arguments {
                    line.push(' ');
                    line.push_str(&quoted_if_spaced(argument));
                }
                line
            }
            Runnable::Run {
                program,
                arguments,
                folder,
                window,
                elevated,
            } => {
                let how = match (window, elevated) {
                    (_, true) => "Runs as administrator",
                    (RunWindow::Hidden, false) => "Runs hidden",
                    (RunWindow::Terminal, false) => "Runs in a terminal",
                    (RunWindow::Normal, false) => "Runs",
                };
                let mut line = format!("{how}: {}", quoted_if_spaced(program));
                for argument in arguments {
                    line.push(' ');
                    line.push_str(&quoted_if_spaced(argument));
                }
                if let Some(folder) = folder {
                    line.push_str(&format!(" (in {folder})"));
                }
                line
            }
            Runnable::Action(action) => format!("Hexway action: {}", action.replace('_', " ")),
            Runnable::Search(query) => format!("Searches Start for \"{query}\""),
        }
    }
}

fn quoted_if_spaced(text: &str) -> String {
    if text.contains(' ') {
        format!("\"{text}\"")
    } else {
        text.to_owned()
    }
}

// #########
// # Steps #
// #########

/// What a step does when it fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnFailure {
    /// Pause and ask: Retry, Skip or Stop.
    Ask,
    Skip,
    Stop,
}

/// What one step runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepRun {
    Do(Runnable),
    /// The quick command with this id.
    Command(String),
    /// A fixed pause, in milliseconds; with `wait = window`, a pause until a
    /// window appears.
    Wait(u32),
    /// Bring the hive with this id forward.
    Hive(String),
}

/// One routine step, as it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutineStep {
    pub id: String,
    pub run: StepRun,
    pub on_failure: OnFailure,
    /// How long it may take to start, in milliseconds.
    pub timeout_milliseconds: u32,
    /// It asks before the routine runs.
    pub ask_first: bool,
    /// Its window keys as written; what it runs decides whether it waits.
    pub window: WindowKeys,
    /// The hive member it rebuilds, `hive_member.<hive>.<member>` in lower
    /// case.
    pub member: Option<String>,
}

// ###########
// # Reading #
// ###########

/// The numbered arguments, in number order.
pub(in crate::config) fn arguments_of(section: &IniSection) -> Vec<String> {
    let mut numbered: Vec<(u32, String)> = section
        .entries()
        .iter()
        .filter_map(|entry| {
            let number = argument_number(&entry.key)?.parse::<u32>().ok()?;
            Some((number, entry.value.clone()))
        })
        .collect();
    numbered.sort_by_key(|(number, _)| *number);
    numbered.into_iter().map(|(_, value)| value).collect()
}

/// A run, from a record whose run keys are known to read.
pub(in crate::config) fn run_of(section: &IniSection, program: String) -> Runnable {
    let window = match non_empty_value(section, "window").map(|value| value.to_ascii_lowercase()) {
        Some(value) if value == "terminal" => RunWindow::Terminal,
        Some(value) if value == "hidden" => RunWindow::Hidden,
        _ => RunWindow::Normal,
    };
    Runnable::Run {
        program,
        arguments: arguments_of(section),
        folder: non_empty_value(section, "folder"),
        window,
        elevated: flag(section, "elevated"),
    }
}

/// A boolean key that reads, or false.
pub(in crate::config) fn flag(section: &IniSection, key: &str) -> bool {
    non_empty_value(section, key).is_some_and(|value| parse_bool(&value) == Ok(true))
}

/// A step that the checks passed, with what it runs and its window keys.
pub(in crate::config) fn step_of(
    section: &IniSection,
    id: &str,
    run: StepRun,
    window: WindowKeys,
) -> RoutineStep {
    let on_failure =
        match non_empty_value(section, "on_failure").map(|value| value.to_ascii_lowercase()) {
            Some(value) if value == "skip" => OnFailure::Skip,
            Some(value) if value == "stop" => OnFailure::Stop,
            _ => OnFailure::Ask,
        };
    let elevated = matches!(&run, StepRun::Do(Runnable::Run { elevated: true, .. }));
    let default = if elevated {
        ELEVATED_TIMEOUT_MILLISECONDS
    } else {
        DEFAULT_TIMEOUT_MILLISECONDS
    };
    let timeout_milliseconds = non_empty_value(section, "timeout_ms")
        .and_then(|value| value.parse::<u32>().ok())
        .map_or(default, |value| {
            value.clamp(TIMEOUT_RANGE.0, TIMEOUT_RANGE.1)
        });
    RoutineStep {
        id: id.to_owned(),
        run,
        on_failure,
        timeout_milliseconds,
        ask_first: flag(section, "ask_first"),
        window,
        member: non_empty_value(section, "member")
            .and_then(|member| super::names::parse_member(&member).ok()),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RunWindow, Runnable};
    use crate::config::start::TileTarget;

    #[test]
    fn only_paths_urls_and_programs_need_trust() {
        let open = |target| Runnable::Open {
            target,
            arguments: Vec::new(),
        };
        assert!(open(TileTarget::Path("C:\\x".to_owned())).needs_trust());
        assert!(open(TileTarget::Url("https://x".to_owned())).needs_trust());
        assert!(!open(TileTarget::App("Pkg!App".to_owned())).needs_trust());
        assert!(!Runnable::Search("x".to_owned()).needs_trust());
        assert!(!Runnable::Action("lock".to_owned()).needs_trust());
        assert!(Runnable::Action("shut_down".to_owned()).is_destructive());
        assert!(!Runnable::Action("lock".to_owned()).is_destructive());
    }

    #[test]
    fn a_description_shows_everything_that_runs() {
        let run = Runnable::Run {
            program: "cargo".to_owned(),
            arguments: vec!["build".to_owned(), "my crate".to_owned()],
            folder: Some("%USERPROFILE%\\Dev".to_owned()),
            window: RunWindow::Hidden,
            elevated: false,
        };
        assert_eq!(
            run.describe(),
            "Runs hidden: cargo build \"my crate\" (in %USERPROFILE%\\Dev)"
        );
    }
}
