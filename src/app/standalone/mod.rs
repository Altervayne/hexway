//! A module's own program run alone, when no Hexway that hosts it runs:
//! `AppState` in the module role (`module_role`), which builds no bar and
//! starts nothing of the taskbar's, opens the tool the launch asked for and
//! ends once nothing of its own is open. Hexway's settings are read for the
//! language and the look, never with a path to save them. The launch reads
//! the window the person was in before anything of its own exists, so the
//! focus goes back there, under a Windows Start menu that launched it. A
//! launch that turns out to be the second of two ends right after it has
//! started, before its tool freezes the screens.

// Submodules.
#[cfg(test)]
mod module_path_tests;
mod module_role;

pub use module_role::AppRole;
pub(crate) use module_role::{Awaited, ModuleEvent, ModuleFacts, ModuleOpen, WORK_CAP, ends_now, module_event};

// -- Crate Imports --
use super::module_presence::installed_modules;
use super::state::{AppState, StartupSettings};
use crate::config::{self, ConfigFile, SettingsSession};
use crate::error::Error;
use crate::platform::{
    ComApartment, Foreground, ForeignWindow, ModuleVerb, ProgramIdentity, Window, digit_key_legend, enumerate_monitors,
    enumerate_windows, finish_starting, foreground, foreign_window, has_owner_window, run_message_loop, trace_start,
    window_cloaked, window_hidden_bits,
};
use module_role::{LaunchFront, launch_front, launch_return};

/// What a module's own program reads of Hexway's files: the config, and the
/// settings read without touching anything. It holds no path, so nothing
/// built from it can save Hexway's settings.
struct ReadOnlySettings {
    config_file: ConfigFile,
    config_file_bytes: Option<Vec<u8>>,
    session: SettingsSession,
}

impl From<ReadOnlySettings> for StartupSettings {
    fn from(read: ReadOnlySettings) -> StartupSettings {
        let ReadOnlySettings { config_file, config_file_bytes, session } = read;
        StartupSettings { config_file, config_file_bytes, session, paths: None }
    }
}

/// Run the module of `identity` alone on its host, `host`, already made, for
/// its tool `verb`, until nothing of it is open.
pub fn run_module(host: Window, identity: ProgramIdentity, verb: ModuleVerb) -> Result<(), Error> {
    let return_to = window_at_launch();
    trace_start("module launch read", String::new);
    let _apartment = ComApartment::enter_single_threaded();
    let monitors = enumerate_monitors()?;
    let (config_file, config_file_bytes) = match config::default_config_path() {
        Some(config_path) => config::load(&config_path),
        None => (ConfigFile::default(), None),
    };
    let session = config::read_settings_only(config::default_settings_paths().as_ref());
    let read = ReadOnlySettings { config_file, config_file_bytes, session };
    trace_start("module settings read", String::new);
    crate::ui::copy::install_legend(digit_key_legend);
    let host_handle = host.handle();
    let mut app_state = AppState::new(host, monitors, read.into(), AppRole::Module(identity), installed_modules())?;
    app_state.start_module()?;
    trace_start("module built", String::new);
    // The second of two launches ends here, having frozen nothing.
    if finish_starting(host_handle, &app_state.hosted_programs()) {
        return Ok(());
    }
    app_state.open_module_verb(verb, return_to);
    trace_start("module tool asked", String::new);
    run_message_loop(&mut app_state)?;
    Ok(())
}

/// The window the person was in at the launch, as `launch_return` reads it
/// from what shows now.
fn window_at_launch() -> Option<ForeignWindow> {
    let in_front = match foreground() {
        Foreground::Window(bits) => foreign_window(bits).map_or(LaunchFront::Nothing, |window| {
            launch_front(bits, &window.class_name(), has_owner_window(bits), window_cloaked(window))
        }),
        Foreground::Hexway | Foreground::Nothing => LaunchFront::Nothing,
    };
    if let LaunchFront::Dialog(bits) = in_front {
        return foreign_window(bits);
    }
    let showing = |reading: &crate::platform::WindowReading| {
        !reading.cloaked && !reading.flags.minimized && !window_hidden_bits(reading.window.bits())
    };
    let shown: Vec<ForeignWindow> =
        enumerate_windows().into_iter().filter(|reading| showing(reading)).map(|reading| reading.window).collect();
    let bits: Vec<isize> = shown.iter().map(|window| window.bits()).collect();
    let chosen = launch_return(in_front, &bits)?;
    shown.into_iter().find(|window| window.bits() == chosen)
}
