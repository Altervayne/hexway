// ##########
// # Hexway #
// ##########
//
// Entry point: run the restore command when asked to, with no window at all;
// otherwise enable DPI awareness, create the host and hand over to a Hexway
// already running, enumerate monitors, load `config.ini` and `settings.ini`,
// build the application state (the host window, one bar per
// screen the settings give one, plus Start), start the bars and the clock,
// spawn the background workers, then run the message loop. The loop returns
// when a close request other than the user's close on Start calls
// `request_exit`; dropping `AppState` then releases every reservation and
// destroys every window.

// A release build has no console window; a debug build keeps one for its
// diagnostics. Without a console, stderr writes are dropped, never failed.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// -- Crate Imports --
mod app;
mod calendar;
mod config;
mod error;
#[cfg(test)]
mod line_cap;
mod locale;
mod platform;
mod render;
mod tray;
mod ui;

use crate::app::{AppState, LaunchMode, StartupSettings};
use crate::config::ConfigFile;
use crate::error::Error;
use crate::platform::{
    ComApartment, OleSession, create_host_window, enable_per_monitor_dpi_awareness,
    enumerate_monitors, finish_starting, hand_over_to_running_hexway, run_message_loop,
};

fn main() -> Result<(), Error> {
    // The restore command touches no window and no setting and never meets
    // another Hexway: it puts the Windows taskbar back and ends.
    if app::launch_mode(std::env::args_os()) == LaunchMode::RestoreShell {
        app::restore_shell();
        return Ok(());
    }
    enable_per_monitor_dpi_awareness()?;
    // The host comes first, before COM and OLE, so a Hexway launched in the
    // same instant sees this one as early as it can. A Hexway already running
    // is asked to open its settings, and this launch ends before it reads,
    // docks or registers anything.
    let host = create_host_window()?;
    if hand_over_to_running_hexway(host.handle()) {
        return Ok(());
    }
    // The UI thread enters its apartment before any worker exists, so it is the
    // process's main apartment. Every window, surface and worker is gone before
    // COM leaves this thread: they all drop with `AppState`, declared after it.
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

    let host_handle = host.handle();
    let mut app_state = AppState::new(host, monitors, startup)?;
    app_state.start()?;
    // A Hexway that started alongside this one unseen, with the lower process
    // id, stays; this one ends itself, and dropping the state undocks it.
    if finish_starting(host_handle) {
        return Ok(());
    }
    app_state.after_started();
    // Start the background workers now that the host window exists, so each has
    // a live target to wake before the loop begins draining messages.
    app_state.spawn_workers()?;

    run_message_loop(&mut app_state)?;
    Ok(())
}
