// ##########
// # Hexway #
// ##########
//
// The Hexway library: every module of the taskbar, and the entry points the
// programs built on it call. `run_hexway` is Hexway itself: enable DPI
// awareness, create the host and hand over to a Hexway already running,
// wait for Explorer's taskbar to answer, enumerate monitors, load
// `config.ini` and `settings.ini`, build the application state (the host
// window, one bar per screen the settings give one, plus Start), start the
// bars and the clock, spawn the background workers, then run the message
// loop. The loop returns when a close request other than the user's close on
// Start calls `request_exit`; dropping `AppState` then releases every
// reservation and destroys every window.
// `run_hexpick` is `hexpick.exe`, `run_hexsnap` `hexsnap.exe` and
// `run_hexspan` `hexspan.exe`: each hands its tool to the Hexway that hosts
// it, or runs it alone.

// -- Crate Imports --
mod app;
mod calendar;
mod config;
mod error;
mod hex_text;
mod hexboard;
mod jump;
#[cfg(test)]
mod line_cap;
mod locale;
mod platform;
mod render;
mod ring;
mod screen_tools;
mod sha256;
mod shortcuts;
mod tray;
mod ui;

pub use crate::app::{
    LaunchMode, SettingsLeft, Settled, UninstallChoice, UninstallReport, UninstallStep, UninstallStop, guard_hexway,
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

use crate::app::{AppRole, AppState, StartupSettings, installed_modules, run_module};
use crate::config::ConfigFile;
use crate::platform::{
    ComApartment, HEXPICK, HEXSNAP, HEXSPAN, HEXWAY, ModuleVerb, OleSession, ProgramIdentity, ShellWaitEnd,
    ShellWorkMark, begin_start_timing, create_host_window, enable_per_monitor_dpi_awareness, enumerate_monitors, finish_starting,
    hand_off_verb, hand_over_launch, hand_over_to_running_hexway, process_at_start, run_message_loop,
    set_program_identity, trace_start, wait_for_shell,
};

/// How long a launch waits for Explorer's taskbar to answer before it ends.
const SHELL_WAIT_LIMIT: std::time::Duration = std::time::Duration::from_secs(120);

/// Run Hexpick, the colour picker: a started Hexway that hosts it opens the
/// loupe, else a Hexpick already running alone, and this launch ends; else
/// it runs the loupe alone and ends once it is closed.
pub fn run_hexpick() -> Result<(), Error> {
    run_module_program(HEXPICK, ModuleVerb::Pick)
}

/// Run Hexsnap, screenshots and screen recordings, as `run_hexpick` runs
/// Hexpick: one capture or recording when no program hosts it.
pub fn run_hexsnap() -> Result<(), Error> {
    run_module_program(HEXSNAP, ModuleVerb::Snap)
}

/// Run Hexspan, the screen ruler, as `run_hexpick` runs Hexpick.
pub fn run_hexspan() -> Result<(), Error> {
    run_module_program(HEXSPAN, ModuleVerb::Measure)
}

/// Run the module program of `identity` for its tool, `verb`.
fn run_module_program(identity: ProgramIdentity, verb: ModuleVerb) -> Result<(), Error> {
    // Every name the host carries is the module's, so it never meets a
    // Hexway as one of its own launches.
    set_program_identity(identity);
    enable_per_monitor_dpi_awareness()?;
    let host = create_host_window()?;
    // A hosting Hexway, or the module's program already running alone,
    // opens the verb; one still starting meets this launch as a second
    // launch does.
    if hand_off_verb(verb) || hand_over_to_running_hexway(host.handle()) {
        return Ok(());
    }
    // No program hosts it: the module runs its tool alone, then ends.
    run_module(host, identity, verb)
}

/// Run Hexway until it quits. `sign_in` marks a launch from sign-in.
pub fn run_hexway(sign_in: bool) -> Result<(), Error> {
    // Every Win32 name the host and its marks carry is Hexway's, set before
    // the host exists.
    set_program_identity(HEXWAY);
    // A start with a slow step says which, once the loop answers.
    begin_start_timing();
    trace_start("process", || process_at_start(sign_in));
    enable_per_monitor_dpi_awareness()?;
    // The host comes first, before COM and OLE, so a Hexway launched in the
    // same instant sees this one as early as it can. A Hexway already running
    // is asked to open its settings, or left alone by a launch from sign-in,
    // and this launch ends before it reads, docks or registers anything.
    let host = create_host_window()?;
    trace_start("host window", String::new);
    if hand_over_launch(host.handle(), sign_in) {
        return Ok(());
    }
    trace_start("single instance settled", String::new);
    // A launch at sign-in can come before Explorer's taskbar answers, and no
    // bar can reserve its band until it does. The wait comes before the
    // monitors and the settings are read, and a wait that rested drops the
    // broadcasts the host heard meanwhile, so everything after it reads
    // fresh. A setup that asks Hexway to quit meanwhile ends this launch.
    if wait_for_shell(SHELL_WAIT_LIMIT)? == ShellWaitEnd::SetupAsked {
        return Ok(());
    }
    // Until the message loop runs, this thread waits on Explorer more than
    // once with nothing read from its queue: a guardian is told so.
    let starting = ShellWorkMark::starting(host.handle());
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
    let mut app_state = AppState::new(host, monitors, startup, AppRole::Hexway, installed_modules())?;
    app_state.start()?;
    // A Hexway that started alongside this one unseen, with the lower process
    // id, stays; this one ends itself, and dropping the state undocks it.
    if finish_starting(host_handle, &app_state.hosted_programs()) {
        return Ok(());
    }
    trace_start("started", String::new);
    app_state.after_started();
    trace_start("features started", String::new);
    // Start the background workers now that the host window exists, so each has
    // a live target to wake before the loop begins draining messages.
    app_state.spawn_workers()?;
    trace_start("workers spawned", String::new);
    app::clear_kept_programs();

    drop(starting);
    trace_start("message loop", String::new);
    run_message_loop(&mut app_state)?;
    Ok(())
}
