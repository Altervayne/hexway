// ###########
// # Hexpick #
// ###########
//
// `hexpick.exe`: the colour picker, and with `--measure` Hexspan, the
// screen ruler, opened in the Hexway that hosts them.

// A release build has no console window; a debug build keeps one for its
// diagnostics.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// -- Crate Imports --
use hexway::{Error, run_hexpick};

fn main() -> Result<(), Error> {
    run_hexpick()
}
