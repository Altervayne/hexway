// ##########
// # Hexway #
// ##########
//
// Entry point: enable DPI awareness, enumerate monitors, load the config, build
// the application state (the host window, one bar per enabled monitor, plus the
// hub), start the bars and the clock, spawn the background workers, then run the
// message loop. The loop returns when a close request other than the user's
// close on the hub calls `request_exit`; dropping `AppState` then releases every
// reservation and destroys every window.

// -- Crate Imports --
mod app;
mod config;
mod error;
mod platform;
mod render;
mod ui;

use crate::app::AppState;
use crate::config::AppConfig;
use crate::error::Error;
use crate::platform::{enable_per_monitor_dpi_awareness, enumerate_monitors, run_message_loop};

fn main() -> Result<(), Error> {
    enable_per_monitor_dpi_awareness()?;

    let monitors = enumerate_monitors()?;

    // Load the user's config, but never let it block startup: a missing or bad
    // file degrades to defaults inside `load`, and an unresolved path (no
    // `%APPDATA%`) simply means there is nothing to read. No `?` here: the config
    // is always an `AppConfig`, never a `Result`.
    let config = match config::default_config_path() {
        Some(config_path) => config::load(&config_path),
        None => {
            eprintln!("hexway: %APPDATA% is unset; using default configuration");
            AppConfig::default()
        }
    };

    let mut app_state = AppState::new(monitors, config)?;
    app_state.start()?;
    // Start background sampling now that the host window exists, so the worker
    // has a live target to wake before the loop begins draining messages.
    app_state.spawn_workers()?;

    run_message_loop(&mut app_state)?;
    Ok(())
}
