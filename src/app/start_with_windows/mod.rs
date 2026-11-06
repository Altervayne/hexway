//! Start with Windows, for Setup, the uninstaller and Settings alike. Two
//! entries can start Hexway at sign-in: the account's logon task, which the
//! Task Scheduler starts as the person signs in, and the `Run` value, which
//! Explorer starts late, in its own queue of startup apps. Turning it on
//! writes the task, then removes the `Run` value and its Task Manager twin,
//! so the two never start Hexway twice; the `Run` value is the fallback when
//! the task is refused, and the only entry a copy that is not the installed
//! one writes. Every entry Hexway writes carries the sign-in argument, so
//! when two still start it, the second leaves without a word, and a command
//! with or without the argument names the same program. An entry the person
//! turned off, the `Run` value on Task Manager's Startup apps page or the
//! task in Task Scheduler, counts as off. Both are read fresh, so a change
//! made elsewhere shows. The hands are a trait, so every decision here is
//! tested without touching this PC.

// Submodules.
mod settings_switch;
#[cfg(test)]
pub(in crate::app) mod sign_in_harness;
#[cfg(test)]
mod start_tests;
#[cfg(test)]
mod switch_tests;
mod system_sign_in;

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use crate::app::SIGN_IN_ARGUMENT;
use crate::app::install_folder::trusted_record;
use crate::platform::{TaskEntry, program_command, starts_program};

pub(in crate::app) use settings_switch::{SignInCache, SwitchJob, SwitchOutcome, serve_switch};
pub(in crate::app) use system_sign_in::SystemSignIn;

/// What each entry asks of Windows.
pub(in crate::app) trait SignInHands {
    /// The `Run` value's command, or `None` when there is none.
    fn read_run(&mut self) -> Result<Option<String>, String>;
    /// Whether Task Manager's twin says the `Run` value is turned off.
    fn run_turned_off(&mut self) -> bool;
    /// Write `command` as the `Run` value, or remove it when `None`.
    fn write_run(&mut self, command: Option<&str>) -> Result<(), String>;
    /// Remove the `Run` value's Task Manager twin.
    fn remove_twin(&mut self) -> Result<(), String>;
    fn read_task(&mut self) -> Result<Option<TaskEntry>, String>;
    /// Register the task, or replace it, to start `program` at sign-in:
    /// turned on when `turn_on`, else as the person left it.
    fn write_task(&mut self, program: &Path, turn_on: bool) -> Result<(), String>;
    /// Delete the task; one that is not there is deleted.
    fn delete_task(&mut self) -> Result<(), String>;
}

/// The `Run` command that starts `program` at sign-in: quoted, with the
/// sign-in argument.
pub(in crate::app) fn run_command(program: &Path) -> String {
    format!("{} {SIGN_IN_ARGUMENT}", program_command(program))
}

/// Whether `command` starts `program`, quoted or not, in any case, with or
/// without the sign-in argument after it.
pub(in crate::app) fn names_program(command: &str, program: &Path) -> bool {
    let command = command.trim();
    let argument_at = command.len().checked_sub(SIGN_IN_ARGUMENT.len()).filter(|&at| {
        command.is_char_boundary(at)
            && command[at..].eq_ignore_ascii_case(SIGN_IN_ARGUMENT)
            && command[..at].ends_with(char::is_whitespace)
    });
    starts_program(argument_at.map_or(command, |at| command[..at].trim_end()), program)
}

/// Both entries, as read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct SignInReadings {
    pub(in crate::app) run: Option<String>,
    pub(in crate::app) run_turned_off: bool,
    pub(in crate::app) task: Option<TaskEntry>,
    /// Why an entry could not be read; it reads as absent.
    pub(in crate::app) unread: Option<String>,
}

impl SignInReadings {
    /// Read the `Run` value and its twin, and the task when `with_task`.
    pub(in crate::app) fn read(hands: &mut dyn SignInHands, with_task: bool) -> SignInReadings {
        let mut unread = None;
        let run = hands.read_run().unwrap_or_else(|error| {
            unread = Some(error);
            None
        });
        let run_turned_off = run.is_some() && hands.run_turned_off();
        let task = match with_task {
            true => hands.read_task().unwrap_or_else(|error| {
                unread.get_or_insert(error);
                None
            }),
            false => None,
        };
        SignInReadings { run, run_turned_off, task, unread }
    }

    /// The commands of the entries turned on: the `Run` value's, the task's.
    fn turned_on(&self) -> impl Iterator<Item = &str> {
        let run = self.run.as_deref().filter(|_| !self.run_turned_off);
        let task = self.task.as_ref().filter(|task| task.enabled).map(|task| task.command.as_str());
        run.into_iter().chain(task)
    }

    /// Whether an entry turned on starts `program`.
    pub(in crate::app) fn starts(&self, program: &Path) -> bool {
        self.turned_on().any(|command| names_program(command, program))
    }

    /// Whether an entry turned on starts another program than `program`.
    pub(in crate::app) fn starts_other(&self, program: &Path) -> bool {
        self.turned_on().any(|command| !names_program(command, program))
    }

    /// Whether an entry turned on is there, whatever it starts.
    pub(in crate::app) fn any_on(&self) -> bool {
        self.turned_on().next().is_some()
    }

    /// Whether either entry is there, on or off.
    pub(in crate::app) fn any(&self) -> bool {
        self.run.is_some() || self.task.is_some()
    }

    /// Whether the task is there and the person turned it off.
    pub(in crate::app) fn task_turned_off(&self) -> bool {
        self.task.as_ref().is_some_and(|task| !task.enabled)
    }

    /// Whether an entry, on or off, starts one of `programs`.
    pub(in crate::app) fn names_any(&self, programs: &[PathBuf]) -> bool {
        let task = self.task.as_ref().map(|task| task.command.as_str());
        let mut commands = self.run.as_deref().into_iter().chain(task);
        commands.any(|command| programs.iter().any(|program| names_program(command, program)))
    }
}

/// Which entry starts the program once Start with Windows is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum PointedBy {
    Task,
    /// The task, and the `Run` value of another program could not go, for
    /// this reason.
    TaskBesideRun(String),
    /// The `Run` value naming the program could not go, for this reason, so
    /// it alone starts the program and the task went again.
    RunKept(String),
    /// The `Run` value: the task may not name the program.
    Run,
    /// The `Run` value, the task refused for this reason; a task of this
    /// program from before goes too, or stays for the second reason.
    RunInstead { refused: String, stale_kept: Option<String> },
}

/// Turn Start with Windows on for `program`: the task when `task_allowed`,
/// turned on when `turn_on`, then the `Run` value and its twin go; else the
/// `Run` value names it, its twin gone so Task Manager shows it on.
pub(in crate::app) fn point_at(
    hands: &mut dyn SignInHands,
    program: &Path,
    task_allowed: bool,
    turn_on: bool,
) -> Result<PointedBy, String> {
    let refused = match task_allowed.then(|| hands.write_task(program, turn_on)) {
        Some(Ok(())) => return Ok(run_gone_after_task(hands, program)),
        Some(Err(refused)) => Some(refused),
        None => None,
    };
    hands.remove_twin()?;
    hands.write_run(Some(&run_command(program)))?;
    Ok(match refused {
        None => PointedBy::Run,
        Some(refused) => PointedBy::RunInstead { refused, stale_kept: remove_task_of(hands, program).err() },
    })
}

/// The switch turned on for `program`: the task, turned on, for the
/// installed copy, the `Run` value for any other.
pub(in crate::app) fn turn_on(hands: &mut dyn SignInHands, program: &Path, installed: bool) -> Result<PointedBy, String> {
    point_at(hands, program, installed, true)
}

/// Once the task is written, the `Run` value and its twin go. A value that
/// will not go and starts this program too stays its one entry: the task
/// goes again.
fn run_gone_after_task(hands: &mut dyn SignInHands, program: &Path) -> PointedBy {
    let Err(error) = hands.remove_twin().and_then(|()| hands.write_run(None)) else {
        return PointedBy::Task;
    };
    let run_names = hands.read_run().ok().flatten().is_some_and(|command| names_program(&command, program));
    match run_names && hands.delete_task().is_ok() {
        true => PointedBy::RunKept(error),
        false => PointedBy::TaskBesideRun(error),
    }
}

/// Delete the task when it starts `program`.
fn remove_task_of(hands: &mut dyn SignInHands, program: &Path) -> Result<(), String> {
    match hands.read_task()? {
        Some(task) if names_program(&task.command, program) => hands.delete_task(),
        _ => Ok(()),
    }
}

/// Turn Start with Windows off: the twin, the `Run` value and the task go,
/// whatever they start.
pub(in crate::app) fn remove_all(hands: &mut dyn SignInHands) -> Result<(), String> {
    hands.remove_twin()?;
    hands.write_run(None)?;
    hands.delete_task()
}

/// What removing the entries of one install came to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct Removal {
    pub(in crate::app) removed: bool,
    /// The command of an entry that starts another program, left alone.
    pub(in crate::app) other: Option<String>,
    /// Why the task could not be read: it may still start the program.
    pub(in crate::app) task_unchecked: Option<String>,
}

/// Remove each entry that starts one of `programs`, and leave any other. A
/// task that cannot be read is said, and the `Run` value is still handled.
pub(in crate::app) fn remove_for_install(hands: &mut dyn SignInHands, programs: &[PathBuf]) -> Result<Removal, String> {
    let names = |command: &str| programs.iter().any(|program| names_program(command, program));
    let mut removal = Removal::default();
    match hands.read_task() {
        Ok(Some(task)) if names(&task.command) => {
            hands.delete_task()?;
            removal.removed = true;
        }
        Ok(Some(task)) => removal.other = Some(task.command),
        Ok(None) => {}
        Err(error) => removal.task_unchecked = Some(error),
    }
    match hands.read_run()? {
        Some(command) if names(&command) => {
            // The twin first: a stop between the two leaves the value that
            // names this install, so a second run removes both.
            hands.remove_twin()?;
            hands.write_run(None)?;
            removal.removed = true;
        }
        Some(command) => removal.other = Some(command),
        None => {}
    }
    Ok(removal)
}

/// Whether the task may name `program`: only the installed copy's, in a
/// folder whose record names it. A copy run from anywhere else, a build
/// among them, keeps to the `Run` value.
pub(in crate::app) fn task_may_name(program: &Path) -> bool {
    program.parent().is_some_and(|folder| trusted_record(folder).is_some())
}
