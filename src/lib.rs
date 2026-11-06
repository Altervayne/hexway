// ##########
// # Hexway #
// ##########
//
// The Hexway library: every module of the taskbar, and the entry points the
// programs built on it call. `run_hexway` is Hexway itself: enable DPI
// awareness, create the host and hand over to a Hexway already running,
// enumerate monitors, load `config.ini` and `settings.ini`, build the
// application state (the host window, one bar per screen the settings give
// one, plus Start), start the bars and the clock, spawn the background
// workers, then run the message loop. The loop returns when a close request
// other than the user's close on Start calls `request_exit`; dropping
// `AppState` then releases every reservation and destroys every window.
// `run_hexpick` is `hexpick.exe`: it hands its verb to the Hexway that
// hosts it, or runs its tool alone.

// -- Crate Imports --
mod app;
mod calendar;
mod config;
mod error;
mod hex_text;
mod jump;
#[cfg(test)]
mod line_cap;
mod locale;
mod platform;
mod render;
mod screen_tools;
mod shortcuts;
mod tray;
mod ui;

pub use crate::app::{
    LaunchMode, SettingsLeft, Settled, UninstallChoice, UninstallReport, UninstallStep, UninstallStop,
    finish_uninstall, launch_mode, restore_shell, run_setup, uninstall, uninstall_this_copy,
};
pub use crate::error::Error;

// What an installer builds an install from: the record beside the programs,
// the Installed apps entry projected from it and written into the registry,
// and the settings save point before a version change.
pub use crate::config::{
    AppsEntryValue, INSTALL_RECORD_SCHEMA, InstallRecord, ProgramRecord, VersionChange, apps_entry_values,
    pin_before_version_change, save_install_record,
};
pub use crate::platform::{APPS_ENTRY_KEY, write_apps_entry};

use crate::app::{AppRole, AppState, StartupSettings, hexpick_verb, run_module};
use crate::config::ConfigFile;
use crate::platform::{
    ComApartment, HEXPICK, HEXWAY, OleSession, create_host_window, enable_per_monitor_dpi_awareness,
    enumerate_monitors, explorer_at_start, finish_starting, hand_off_verb, hand_over_to_running_hexway,
    run_message_loop, set_program_identity, trace_start,
};

/// Run Hexpick for this launch's arguments: `--measure` asks for Hexspan,
/// anything else for the loupe. A started Hexway that hosts Hexpick opens
/// it, else a Hexpick already running alone, and this launch ends; else it
/// runs the tool alone and ends once it is closed.
pub fn run_hexpick() -> Result<(), Error> {
    // Every name the host carries is Hexpick's, so it never meets a Hexway
    // as one of its own launches.
    set_program_identity(HEXPICK);
    enable_per_monitor_dpi_awareness()?;
    let verb = hexpick_verb(std::env::args_os());
    let host = create_host_window()?;
    // A hosting Hexway, or a Hexpick already running alone, opens the verb;
    // one still starting meets this launch as a second launch does.
    if hand_off_verb(verb) || hand_over_to_running_hexway(host.handle()) {
        return Ok(());
    }
    // No Hexway hosts it: Hexpick runs its tool alone, then ends.
    run_module(host, HEXPICK, verb)
}

/// Run Hexway until it quits.
pub fn run_hexway() -> Result<(), Error> {
    // Every Win32 name the host and its marks carry is Hexway's, set before
    // the host exists.
    set_program_identity(HEXWAY);
    trace_start("process", explorer_at_start);
    enable_per_monitor_dpi_awareness()?;
    // The host comes first, before COM and OLE, so a Hexway launched in the
    // same instant sees this one as early as it can. A Hexway already running
    // is asked to open its settings, and this launch ends before it reads,
    // docks or registers anything.
    let host = create_host_window()?;
    trace_start("host window", String::new);
    if hand_over_to_running_hexway(host.handle()) {
        return Ok(());
    }
    trace_start("single instance settled", String::new);
    // The UI thread enters its apartment before any worker exists, so it is the
    // process's main apartment. Every window, surface and worker is gone before
    // COM leaves this thread: they all drop with `AppState`, declared after it.
    let _apartment = ComApartment::enter_single_threaded();
    // OLE goes inside the apartment and leaves before it; the bars revoke
    // their drop targets as `AppState` drops, before this does.
    let _ole = OleSession::enter();
    trace_start("apartment and OLE", String::new);

    let monitors = enumerate_monitors()?;
    trace_start("monitors", || format!("({} monitors)", monitors.len()));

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
    trace_start("settings loaded", String::new);
    let startup = StartupSettings {
        config_file,
        config_file_bytes,
        session,
        paths,
    };

    ui::copy::install_legend(platform::digit_key_legend);
    let host_handle = host.handle();
    let mut app_state = AppState::new(host, monitors, startup, AppRole::Hexway)?;
    app_state.start()?;
    // A Hexway that started alongside this one unseen, with the lower process
    // id, stays; this one ends itself, and dropping the state undocks it.
    if finish_starting(host_handle) {
        return Ok(());
    }
    trace_start("started", String::new);
    app_state.after_started();
    // Start the background workers now that the host window exists, so each has
    // a live target to wake before the loop begins draining messages.
    app_state.spawn_workers()?;
    trace_start("workers spawned", String::new);

    trace_start("message loop", String::new);
    run_message_loop(&mut app_state)?;
    Ok(())
}
