// ################
// # Hexway Setup #
// ################
//
// `hexway-setup.exe`: installs, updates or repairs Hexway for the person
// running it, from the copy of `hexway.exe` it carries.

// A release build has no console window; a debug build keeps one for its
// diagnostics.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// -- Std Imports --
use std::process::ExitCode;

fn main() -> ExitCode {
    hexway::run_setup()
}
