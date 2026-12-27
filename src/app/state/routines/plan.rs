//! What a quick command or a routine step does, resolved for running: each
//! `Runnable` the records hold becomes a launch (with its window, folder and
//! elevation), a Hexway action, a fixed wait, or a reason it cannot run. A
//! routine becomes a plan of such steps, a command step taking the command it
//! names. The words the chip and the ask use come from here too: a short label
//! per step, and the full line of what runs, `%VAR%` shown expanded and as
//! written.

// -- Std Imports --
use std::borrow::Cow;
use std::time::Duration;

// -- Crate Imports --
use super::super::hive_words::hive_phrase;
use super::window_plan::{finish_index, window_work};
use crate::app::routine::{PlannedStep, RunPlan, StepWork};
use crate::config::{
    direction_marks_shown,
    CommandRecord, HiveRecord, ModuleSet, RoutineRecord, RunWindow, Runnable, StepRun, TileTarget,
};
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::platform::{InstalledApp, LaunchRequest, LaunchWindow, expand_environment_variables};
use crate::ui::QuickAction;
use crate::ui::copy::{Phrase, builtin_name, describe_run, not_added_reason, routine_phrase, seconds_phrase};

const CANNOT_OPEN: TemplateKey<1> = TemplateKey::new("run.cannot_open", ["target"]);
const NO_ACTION: TemplateKey<1> = TemplateKey::new("run.no_action", ["action"]);
const SEARCH_IN_ROUTINE: TextKey = TextKey::new("run.search_in_routine");
const COMMAND_GONE: TemplateKey<1> = TemplateKey::new("run.command_gone", ["command"]);
const SEARCH_LABEL: TemplateKey<1> = TemplateKey::new("run.search_label", ["query"]);
const WAITING: TemplateKey<1> = TemplateKey::new("routine.waiting", ["time"]);
/// What a line with a `%VAR%` in it adds: the line as it expands here.
const EXPANDED: TemplateKey<2> = TemplateKey::new("trust.step.expanded", ["line", "expanded"]);

/// The Hexway action a token names, if this build has it.
pub(in crate::app::state) fn action_named(token: &str) -> Option<QuickAction> {
    Some(match token {
        "lock" => QuickAction::Lock,
        "show_desktop" => QuickAction::ShowDesktop,
        "snip" => QuickAction::Snip,
        "snip_region" => QuickAction::SnipRegion,
        "snip_window" => QuickAction::SnipWindow,
        "snip_screen" => QuickAction::SnipScreen,
        "snip_all_screens" => QuickAction::SnipAllScreens,
        "snip_text" => QuickAction::SnipText,
        "snip_video" => QuickAction::SnipVideo,
        "measure" => QuickAction::Measure,
        "pick_colour" => QuickAction::PickColour,
        "settings" => QuickAction::OpenSettings,
        "hexway_config" => QuickAction::OpenHexwayConfig,
        "hexway_settings" => QuickAction::OpenHexwaySettings,
        "sign_out" => QuickAction::SignOut,
        "restart" => QuickAction::Restart,
        "shut_down" => QuickAction::ShutDown,
        "task_manager" => QuickAction::TaskManager,
        "file_explorer" => QuickAction::FileExplorer,
        "calculator" => QuickAction::Calculator,
        "clipboard_history" => QuickAction::ClipboardHistory,
        "emoji_panel" => QuickAction::EmojiPanel,
        "recycle_bin" => QuickAction::RecycleBin,
        "run_dialog" => QuickAction::RunDialog,
        "terminal" => QuickAction::Terminal,
        "terminal_admin" => QuickAction::TerminalAdmin,
        "control_panel" => QuickAction::ControlPanel,
        "user_folder" => QuickAction::PersonalFolder,
        "downloads" => QuickAction::Downloads,
        "documents" => QuickAction::Documents,
        "pictures" => QuickAction::Pictures,
        "music" => QuickAction::Music,
        "videos" => QuickAction::Videos,
        "this_pc" => QuickAction::ThisPc,
        _ => return None,
    })
}

/// What running `run` does.
pub(in crate::app::state) fn work_of(run: &Runnable) -> StepWork {
    match run {
        Runnable::Open { target, arguments } => {
            let opened = match target {
                TileTarget::App(name) => format!("shell:AppsFolder\\{name}"),
                TileTarget::Path(path) | TileTarget::Url(path) => path.clone(),
                other => {
                    let reason = Phrase::new(CANNOT_OPEN).with("target", other.to_text());
                    return StepWork::Unavailable(reason);
                }
            };
            StepWork::Launch {
                request: LaunchRequest {
                    target: opened,
                    arguments: arguments.clone(),
                    verbatim_arguments: false,
                    directory: None,
                    window: LaunchWindow::Normal,
                    literal: false,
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
                    verbatim_arguments: false,
                    directory,
                    window,
                    literal: false,
                },
                watch_exit: window == LaunchWindow::Hidden,
            }
        }
        Runnable::Action(token) => match action_named(token) {
            Some(action) => StepWork::Action(action),
            None => StepWork::Unavailable(Phrase::new(NO_ACTION).with("action", token.clone())),
        },
        Runnable::Search(_) => StepWork::Unavailable(Phrase::new(SEARCH_IN_ROUTINE)),
    }
}

/// What a step running `run` does while `not_added` are not: an action
/// whose module is missing cannot run, and names it.
fn step_work(run: &Runnable, not_added: ModuleSet) -> StepWork {
    match work_of(run) {
        StepWork::Action(action) => match action.needs().lacks(not_added) {
            Some(module) => StepWork::NotAdded(not_added_reason(module)),
            None => StepWork::Action(action),
        },
        work => work,
    }
}

/// A short name for what `run` does: the app, the file or the program.
pub(in crate::app::state) fn label_of(run: &Runnable, app_name: &dyn Fn(&str) -> Option<String>) -> Phrase {
    let last_part = |text: &str| {
        let trimmed = text.trim_end_matches(['\\', '/']);
        trimmed
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(trimmed)
            .to_owned()
    };
    let label = match run {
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
        Runnable::Action(token) => match builtin_name(token) {
            Some(name) => return Phrase::new(name),
            None => token.replace('_', " "),
        },
        Runnable::Search(query) => return Phrase::new(SEARCH_LABEL).with("query", query.clone()),
    };
    Phrase::verbatim(label)
}

/// The full line of what `run` does, an app by its listed name, with every
/// `%VAR%` it holds also shown expanded.
pub(in crate::app::state) fn ask_line_of(
    run: &Runnable,
    catalog: &Catalog,
    app_name: &dyn Fn(&str) -> Option<String>,
) -> String {
    let line = describe_run(run, catalog, app_name);
    let expanding = line.clone();
    with_expansion(line, &expanding, catalog)
}

/// `line`, followed by what `expanding` expands to here when it holds a
/// `%VAR%`. A character that turns the text's direction is spelled out.
pub(in crate::app::state) fn with_expansion(line: String, expanding: &str, catalog: &Catalog) -> String {
    let expanded = expand_environment_variables(expanding);
    if expanded == expanding {
        direction_marks_shown(&line)
    } else {
        direction_marks_shown(&catalog.fill(EXPANDED, [&line, &expanded]))
    }
}

/// The name a hive step shows: the hive's own, or its section when the hive
/// is gone.
pub(in crate::app::state) fn hive_step_name(hives: &[HiveRecord], id: &str) -> Phrase {
    hives.iter().find(|hive| hive.id == id).map_or_else(
        || Phrase::verbatim(format!("hive.{id}")),
        |hive| hive_phrase(hive.name.as_deref()),
    )
}

/// The plan of a usable routine. A command step runs the command it names; a
/// hive step shows the name of one of `hives`; a step running something of
/// its own runs what `own` (`own_runs`) holds for it, its app target
/// re-matched among `apps` when the stored entry is gone; an action of a
/// module of `not_added` does not run.
pub(in crate::app::state) fn plan_of(
    routine: &RoutineRecord,
    commands: &[CommandRecord],
    hives: &[HiveRecord],
    own: &[Option<Cow<'_, Runnable>>],
    (apps, not_added): (&[InstalledApp], ModuleSet),
    app_name: &dyn Fn(&str) -> Option<String>,
) -> Option<RunPlan> {
    if !routine.usable {
        return None;
    }
    let steps = routine
        .steps
        .iter()
        .enumerate()
        .map(|(index, step)| {
            let command = |id: &str| commands.iter().find(|command| command.id == id);
            let run = match &step.run {
                StepRun::Do(stored) => {
                    Some(own.get(index).and_then(Option::as_deref).unwrap_or(stored))
                }
                StepRun::Command(id) => command(id).map(|command| &command.run),
                StepRun::Wait(_) | StepRun::Hive(_) => None,
            };
            let (label, work) = match &step.run {
                StepRun::Do(stored) => {
                    let run = run.unwrap_or(stored);
                    (label_of(run, app_name), step_work(run, not_added))
                }
                StepRun::Command(id) => match command(id) {
                    Some(command) => (Phrase::verbatim(&command.name), step_work(&command.run, not_added)),
                    None => (
                        Phrase::verbatim(format!("command.{id}")),
                        StepWork::Unavailable(
                            Phrase::new(COMMAND_GONE).with("command", format!("command.{id}")),
                        ),
                    ),
                },
                StepRun::Wait(milliseconds) => (
                    Phrase::new(WAITING)
                        .with_phrase("time", seconds_phrase(u64::from(*milliseconds))),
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
        name: routine_phrase(&routine.name),
        steps,
        finish_on: finish_index(routine),
    })
}
