// ##########
// # Hexway #
// ##########
//
// Entry point: enable DPI awareness, enumerate monitors, load `config.ini` and
// `settings.ini`, build the application state (the host window, one bar per
// screen the settings give one, plus Start), start the bars and the clock,
// spawn the background workers, then run the message loop. The loop returns
// when a close request other than the user's close on Start calls
// `request_exit`; dropping `AppState` then releases every reservation and
// destroys every window.

// -- Crate Imports --
mod app;
mod config;
mod error;
#[cfg(test)]
mod line_cap;
mod platform;
mod render;
mod ui;

use crate::app::{AppState, StartupSettings};
use crate::config::ConfigFile;
use crate::error::Error;
use crate::platform::{
    ComApartment, OleSession, enable_per_monitor_dpi_awareness, enumerate_monitors,
    run_message_loop,
};

fn main() -> Result<(), Error> {
    enable_per_monitor_dpi_awareness()?;
    // The UI thread enters its apartment before any worker exists, so it is the
    // process's main apartment. Declared first, it drops last: every window,
    // surface and worker is gone before COM leaves this thread.
    let _apartment = ComApartment::enter_single_threaded();
    // OLE goes inside the apartment and leaves before it; the bars revoke
    // their drop targets as `AppState` drops, before this does.
    let _ole = OleSession::enter();

    let monitors = enumerate_monitors()?;

    // Load both settings files, but never let either block startup: a missing or
    // bad file degrades to defaults inside its loader, and an unresolved path
    // (no `%APPDATA%`) simply means there is nothing to read. No `?` here: each
    // load always yields a usable value, never a `Result`. Nothing is written.
    let (config_file, config_file_bytes) = match config::default_config_path() {
        Some(config_path) => config::load(&config_path),
        None => {
            eprintln!("hexway: %APPDATA% is unset; using default configuration");
            (ConfigFile::default(), None)
        }
    };
    let paths = config::default_settings_paths();
    let session = config::load_settings(paths.as_ref());
    let startup = StartupSettings {
        config_file,
        config_file_bytes,
        session,
        paths,
    };

    let mut app_state = AppState::new(monitors, startup)?;
    app_state.start()?;
    // Start the background workers now that the host window exists, so each has
    // a live target to wake before the loop begins draining messages.
    app_state.spawn_workers()?;

    run_message_loop(&mut app_state)?;
    Ok(())
}
