//! The entries' hands on this PC: the current user's `Run` value and its
//! Task Manager twin in the registry, and the account's logon task in the
//! Task Scheduler, which starts the program with the sign-in argument, so a
//! Hexway already running leaves the start without a word. Called on a
//! thread inside a COM apartment.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::SignInHands;
use crate::app::SIGN_IN_ARGUMENT;
use crate::platform::{
    SIGN_IN_APPROVED, SIGN_IN_RUN, TaskEntry, delete_sign_in_task, read_run_value, read_sign_in_task, turned_off,
    write_run_value, write_sign_in_task,
};

/// The real entries.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::app) struct SystemSignIn;

impl SignInHands for SystemSignIn {
    fn read_run(&mut self) -> Result<Option<String>, String> {
        read_run_value(SIGN_IN_RUN).map_err(|error| error.to_string())
    }

    fn run_turned_off(&mut self) -> bool {
        turned_off(SIGN_IN_APPROVED)
    }

    fn write_run(&mut self, command: Option<&str>) -> Result<(), String> {
        write_run_value(SIGN_IN_RUN, command).map_err(|error| error.to_string())
    }

    fn remove_twin(&mut self) -> Result<(), String> {
        write_run_value(SIGN_IN_APPROVED, None).map_err(|error| error.to_string())
    }

    fn read_task(&mut self) -> Result<Option<TaskEntry>, String> {
        read_sign_in_task().map_err(|error| error.to_string())
    }

    fn write_task(&mut self, program: &Path, turn_on: bool) -> Result<(), String> {
        write_sign_in_task(program, SIGN_IN_ARGUMENT, turn_on).map_err(|error| error.to_string())
    }

    fn delete_task(&mut self) -> Result<(), String> {
        delete_sign_in_task().map_err(|error| error.to_string())
    }
}
