// ###########
// # Hexspan #
// ###########
//
// `hexspan.exe`: the screen ruler. A launch hands it to a running Hexway
// that hosts it, else to a Hexspan already running alone; with neither, it
// runs the ruler alone and ends once nothing of it is open.

// A release build has no console window; a debug build keeps one for its
// diagnostics.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// -- Crate Imports --
use hexway::{Error, run_hexspan};

fn main() -> Result<(), Error> {
    run_hexspan()
}
