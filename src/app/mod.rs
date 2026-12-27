//! Orchestration and owned state. Holds the application's top-level state and
//! wiring, plus the app-layer error that composes this layer's own failures
//! upward, mirroring how `platform` and `render` compose theirs.

// -- Std Imports --
use std::error::Error as StandardError;
use std::fmt::{self, Display, Formatter};

// Submodules.
mod account;
mod arranger_jobs;
mod arranger_watch;
mod busy_marks;
mod guardian;
mod carried_language;
mod hexpick_writer;
mod history_writer;
mod hives;
mod input_words;
mod install_folder;
mod installer;
mod installer_window;
mod launch_mode;
mod licence_beside;
mod loop_worker;
mod module_history;
mod module_presence;
mod own_window_icon;
mod power_command;
mod quiet;
mod quit_bound;
mod quit_programs;
mod request_worker;
mod routine;
mod session_end;
mod shelf_copies;
mod settings_watch;
mod settings_writer;
mod slow_start;
mod standalone;
mod start_with_windows;
mod state;
mod status;
mod takeover;
mod terminal;
mod tip_surface;
mod theme_choice;
mod uninstall;
mod update;
mod windows;
mod worker_stops;
mod workers;

// Re-exported for the programs built on the library.
pub use module_presence::installed_modules;
pub use standalone::{AppRole, run_module};
pub use state::{AppState, StartupSettings};
#[cfg(test)]
pub(crate) use state::{cascade_placement, leading_placement};
pub use guardian::guard_hexway;
pub use installer::{clear_kept_programs, run_setup};
pub use launch_mode::{LaunchMode, launch_mode};
pub use launch_mode::SIGN_IN_ARGUMENT;
pub use takeover::{Settled, restore_shell};
pub use uninstall::{
    SettingsLeft, UninstallChoice, UninstallReport, UninstallStep, UninstallStop, finish_uninstall, uninstall,
    uninstall_this_copy,
};

// -- Crate Imports --
use workers::WorkerSpawnError;

// #########
// # Error #
// #########
//
// The app layer's error enum. Orchestration failures that are neither a Win32
// nor a GPU fault (currently only a worker that fails to spawn) surface here
// and compose into `crate::Error`, the same shape `platform` and `render` use.

#[derive(Debug)]
pub enum Error {
    WorkerSpawn(WorkerSpawnError),
}

impl Display for Error {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Error::WorkerSpawn(worker_spawn_error) => {
                write!(formatter, "worker spawn error: {worker_spawn_error}")
            }
        }
    }
}

impl StandardError for Error {
    fn source(&self) -> Option<&(dyn StandardError + 'static)> {
        match self {
            Error::WorkerSpawn(worker_spawn_error) => Some(worker_spawn_error),
        }
    }
}

impl From<WorkerSpawnError> for Error {
    fn from(worker_spawn_error: WorkerSpawnError) -> Self {
        Error::WorkerSpawn(worker_spawn_error)
    }
}

// ##############
// # Line guard #
// ##############

#[cfg(test)]
mod tests {
    // Each file holds one concern of the application layer; the cap counts the
    // lines above a file's test module, for every `.rs` file under this
    // directory. The state files keep their own, tighter cap besides.
    const MAXIMUM_CODE_LINES_PER_FILE: usize = 300;

    #[test]
    fn every_app_file_stays_within_the_line_cap() {
        crate::line_cap::assert_code_lines_within("src/app", MAXIMUM_CODE_LINES_PER_FILE);
    }
}
