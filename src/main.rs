// ##########
// # Hexway #
// ##########
//
// Entry point. M0 brings up a single docked bar on the primary monitor's bottom
// edge with a live clock: enable DPI awareness, enumerate monitors, build the
// application state (which constructs the bars through the multi-monitor model),
// start the bars, then run the message loop.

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
    // `%APPDATA%`) simply means there is nothing to read. No `?` here — the config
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
    // Start background sampling now that the windows exist and are shown, so the
    // worker has a live target to wake before the loop begins draining messages.
    app_state.spawn_workers()?;

    run_message_loop(&mut app_state)?;
    Ok(())
}
