// ###########
// # Hexsnap #
// ###########
//
// `hexsnap.exe`: screenshots, screen recordings and text from the screen. A
// launch hands it to a running Hexway that hosts it, else to a Hexsnap
// already running alone; with neither, it runs one capture or recording
// alone and ends once nothing of it is open.

// A release build has no console window; a debug build keeps one for its
// diagnostics.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// -- Crate Imports --
use hexway::{Error, run_hexsnap};

fn main() -> Result<(), Error> {
    run_hexsnap()
}
