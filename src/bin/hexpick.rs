// ###########
// # Hexpick #
// ###########
//
// `hexpick.exe`: the colour picker, and with `--measure` Hexspan, the
// screen ruler. A launch hands its tool to a running Hexway that hosts it,
// else to a Hexpick already running alone; with neither, it runs the tool
// alone and ends once nothing of it is open.

// A release build has no console window; a debug build keeps one for its
// diagnostics.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// -- Crate Imports --
use hexway::{Error, run_hexpick};

fn main() -> Result<(), Error> {
    run_hexpick()
}
