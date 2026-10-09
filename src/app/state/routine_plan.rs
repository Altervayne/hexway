//! What a quick command or a routine step does, resolved for running: each
//! `Runnable` the records hold becomes a launch (with its window, folder and
//! elevation), a Hexway action, a fixed wait, or a reason it cannot run. A
//! routine becomes a plan of such steps, a command step taking the command it
//! names. The words the chip and the ask use come from here too: a short label
//! per step, and the full line of what runs, `%VAR%` shown expanded and as
//! written.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::routine_window_plan::{finish_index, window_work};
use crate::app::routine::{PlannedStep, RunPlan, StepWork};
use crate::config::{
    CommandRecord, HiveRecord, RoutineRecord, RunWindow, Runnable, StepRun, TileTarget,
};
use crate::platform::{InstalledApp, LaunchRequest, LaunchWindow, expand_environment_variables};
use crate::ui::QuickAction;

/// The Hexway action a token names, if this build has it.
pub(super) fn action_named(token: &str) -> Option<QuickAction> {
    Some(match token {
        "lock" => QuickAction::Lock,
        "show_desktop" => QuickAction::ShowDesktop,
        "snip" => QuickAction::Snip,
        "settings" => QuickAction::OpenSettings,
        "hexway_config" => QuickAction::OpenHexwayConfig,
        "hexway_settings" => QuickAction::OpenHexwaySettings,
        "sign_out" => QuickAction::SignOut,
        "restart" => QuickAction::Restart,
        "shut_down" => QuickAction::ShutDown,
        _ => return None,
    })
}

/// What running `run` does.
pub(super) fn work_of(run: &Runnable) -> StepWork {
    match run {
        Runnable::Open { target, arguments } => {
            let opened = match target {
                TileTarget::App(name) => format!("shell:AppsFolder\\{name}"),
                TileTarget::Path(path) | TileTarget::Url(path) => path.clone(),
                other => {
                    return StepWork::Unavailable(format!("{} cannot be opened", other.to_text()));
                }
            };
            StepWork::Launch {
                request: LaunchRequest {
                    target: opened,
                    arguments: arguments.clone(),
                    directory: None,
                    window: LaunchWindow::Normal,
                },
                watch_exit: false,
            }
        }
        Runnable::Run {
            program,
            arguments,
            folder,
            window,
            elevated,
        } => {
            let window = match (window, elevated) {
                (_, true) => LaunchWindow::Elevated,
                (RunWindow::Hidden, false) => LaunchWindow::Hidden,
                (RunWindow::Terminal, false) => LaunchWindow::Terminal,
                (RunWindow::Normal, false) => LaunchWindow::Normal,
            };
            let directory = folder.clone().or_else(|| {
                if program.contains(['\\', '/']) {
                    let trimmed = program.trim_end_matches(['\\', '/']);
                    trimmed
                        .rsplit_once(['\\', '/'])
                        .map(|(parent, _)| parent.to_owned())
                } else {
                    Some("%USERPROFILE%".to_owned())
                }
            });
            StepWork::Launch {
                request: LaunchRequest {
                    target: program.clone(),
                    arguments: arguments.clone(),
                    directory,
                    window,
                },
                watch_exit: window == LaunchWindow::Hidden,
            }
        }
        Runnable::Action(token) => match action_named(token) {
            Some(action) => StepWork::Action(action),
            None => StepWork::Unavailable(format!("Hexway has no action '{token}'")),
        },
        Runnable::Search(_) => StepWork::Unavailable(
            "a search opens Start with its query, so a routine does not run one".to_owned(),
        ),
    }
}

/// A short name for what `run` does: the app, the file or the program.
pub(super) fn label_of(run: &Runnable, app_name: &dyn Fn(&str) -> Option<String>) -> String {
    let last_part = |text: &str| {
        let trimmed = text.trim_end_matches(['\\', '/']);
        trimmed
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(trimmed)
            .to_owned()
    };
    match run {
        Runnable::Open {
            target: TileTarget::App(name),
            ..
        } => app_name(name).unwrap_or_else(|| last_part(name)),
        Runnable::Open {
            target: TileTarget::Url(url),
            ..
        } => {
            let host = url.split_once("://").map_or(url.as_str(), |(_, rest)| rest);
            host.split(['/', '?', '#'])
                .next()
                .unwrap_or(host)
                .to_owned()
        }
        Runnable::Open { target, .. } => last_part(&target.to_text()),
        Runnable::Run { program, .. } => last_part(program),
        Runnable::Action(token) => token.replace('_', " "),
        Runnable::Search(query) => format!("search {query}"),
    }
}

/// The full line of what `run` does, with every `%VAR%` it holds also shown
/// expanded.
pub(super) fn ask_line_of(run: &Runnable) -> String {
    let line = run.describe();
    let expanded = expand_environment_variables(&line);
    if expanded == line {
        line
    } else {
        format!("{line} [here: {expanded}]")
    }
}

/// The name a hive step shows: the hive's own, or its section when the hive
/// is gone.
pub(super) fn hive_step_name(hives: &[HiveRecord], id: &str) -> String {
    hives
        .iter()
        .find(|hive| hive.id == id)
        .map_or_else(|| format!("hive.{id}"), |hive| hive.shown_name().to_owned())
}

/// The plan of a usable routine. A command step runs the command it names; a
/// hive step shows the name of one of `hives`.
pub(super) fn plan_of(
    routine: &RoutineRecord,
    commands: &[CommandRecord],
    hives: &[HiveRecord],
    apps: &[InstalledApp],
    app_name: &dyn Fn(&str) -> Option<String>,
) -> Option<RunPlan> {
    if !routine.usable {
        return None;
    }
    let steps = routine
        .steps
        .iter()
        .map(|step| {
            let command = |id: &str| commands.iter().find(|command| command.id == id);
            let run = match &step.run {
                StepRun::Do(run) => Some(run),
                StepRun::Command(id) => command(id).map(|command| &command.run),
                StepRun::Wait(_) | StepRun::Hive(_) => None,
            };
            let (label, work) = match &step.run {
                StepRun::Do(run) => (label_of(run, app_name), work_of(run)),
                StepRun::Command(id) => match command(id) {
                    Some(command) => (command.name.clone(), work_of(&command.run)),
                    None => (
                        format!("command.{id}"),
                        StepWork::Unavailable(format!("command.{id} is gone")),
                    ),
                },
                StepRun::Wait(milliseconds) => (
                    format!("Waiting {}", seconds_text(*milliseconds)),
                    StepWork::Wait(Duration::from_millis(u64::from(*milliseconds))),
                ),
                StepRun::Hive(id) => (hive_step_name(hives, id), StepWork::Hive(id.clone())),
            };
            PlannedStep {
                window: window_work(step, run, &work, apps),
                label,
                work,
                on_failure: step.on_failure,
                timeout: Duration::from_millis(u64::from(step.timeout_milliseconds)),
            }
        })
        .collect();
    Some(RunPlan {
        routine: routine.id.clone(),
        name: routine.name.clone(),
        steps,
        finish_on: finish_index(routine),
    })
}

/// A wait as it reads, to the tenth of a second and never rounded up: "2 s",
/// "2.5 s", "0.1 s", and "under 0.1 s" for anything shorter but not none.
pub(super) fn seconds_text(milliseconds: u32) -> String {
    let tenths = milliseconds / 100;
    match (tenths, tenths % 10) {
        (0, _) if milliseconds > 0 => "under 0.1 s".to_owned(),
        (_, 0) => format!("{} s", tenths / 10),
        (_, tenth) => format!("{}.{tenth} s", tenths / 10),
    }
}
