//! Start with Windows' entries held in memory, for the tests of the
//! decisions, Setup, the uninstaller and Settings: each call is listed, the
//! task can be refused, the reads can fail, the `Run` value can refuse to
//! change, and a clone shares the entries, so a test reads what a run it
//! handed one to did. A task registered again keeps the person's off unless
//! turned on, as the real hands do.

// -- Std Imports --
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

// -- Crate Imports --
use super::SignInHands;
use crate::app::SIGN_IN_ARGUMENT;
use crate::platform::{TaskEntry, program_command};

/// What the Task Scheduler says when it refuses, as the real hands word it.
pub(in crate::app) const TASK_REFUSED: &str = "the Task Scheduler refused to register the task (hresult 0x80070005)";

/// The entries, and the calls made on them.
#[derive(Clone, Debug, Default)]
pub(in crate::app) struct FakeEntries {
    pub(in crate::app) run: Option<String>,
    pub(in crate::app) run_turned_off: bool,
    pub(in crate::app) task: Option<TaskEntry>,
    pub(in crate::app) task_refused: bool,
    /// Both reads fail.
    pub(in crate::app) reads_fail: bool,
    /// Only the task's read fails.
    pub(in crate::app) task_unreadable: bool,
    /// Writing or removing the `Run` value fails.
    pub(in crate::app) run_stuck: bool,
    pub(in crate::app) calls: Vec<String>,
}

/// Hands over shared entries.
#[derive(Clone, Debug, Default)]
pub(in crate::app) struct FakeSignIn(Arc<Mutex<FakeEntries>>);

impl FakeSignIn {
    pub(in crate::app) fn with(entries: FakeEntries) -> FakeSignIn {
        FakeSignIn(Arc::new(Mutex::new(entries)))
    }

    /// A copy of the entries as they are now: a test never holds the lock,
    /// so no read of it can wait on another.
    pub(in crate::app) fn entries(&self) -> FakeEntries {
        self.lock().clone()
    }

    fn lock(&self) -> MutexGuard<'_, FakeEntries> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn noted(&self, call: String) -> MutexGuard<'_, FakeEntries> {
        let mut entries = self.lock();
        entries.calls.push(call);
        entries
    }
}

/// The task that starts `program` at sign-in, turned on as written.
pub(in crate::app) fn task_for(program: &str) -> TaskEntry {
    TaskEntry { command: program_command(Path::new(program)), arguments: SIGN_IN_ARGUMENT.to_owned(), enabled: true }
}

impl SignInHands for FakeSignIn {
    fn read_run(&mut self) -> Result<Option<String>, String> {
        let entries = self.noted("read run".to_owned());
        if entries.reads_fail { Err("the registry refused".to_owned()) } else { Ok(entries.run.clone()) }
    }

    fn run_turned_off(&mut self) -> bool {
        self.lock().run_turned_off
    }

    fn write_run(&mut self, command: Option<&str>) -> Result<(), String> {
        let mut entries = self.noted(format!("write run {command:?}"));
        if entries.run_stuck {
            return Err("the registry refused (win32 error 0x00000005)".to_owned());
        }
        entries.run = command.map(str::to_owned);
        Ok(())
    }

    fn remove_twin(&mut self) -> Result<(), String> {
        self.noted("remove twin".to_owned()).run_turned_off = false;
        Ok(())
    }

    fn read_task(&mut self) -> Result<Option<TaskEntry>, String> {
        let entries = self.noted("read task".to_owned());
        if entries.reads_fail || entries.task_unreadable {
            return Err("the Task Scheduler refused".to_owned());
        }
        Ok(entries.task.clone())
    }

    fn write_task(&mut self, program: &Path, turn_on: bool) -> Result<(), String> {
        let mut entries = self.noted(format!("write task {} on {turn_on}", program.display()));
        if entries.task_refused {
            return Err(TASK_REFUSED.to_owned());
        }
        let enabled = turn_on || entries.task.as_ref().is_none_or(|task| task.enabled);
        entries.task = Some(TaskEntry { enabled, ..task_for(&program.to_string_lossy()) });
        Ok(())
    }

    fn delete_task(&mut self) -> Result<(), String> {
        self.noted("delete task".to_owned()).task = None;
        Ok(())
    }
}
