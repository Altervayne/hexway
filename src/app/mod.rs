//! Orchestration and owned state. Holds the application's top-level state and
//! wiring, plus the app-layer error that composes this layer's own failures
//! upward, mirroring how `platform` and `render` compose theirs.

// -- Std Imports --
use std::error::Error as StandardError;
use std::fmt::{self, Display, Formatter};

// Submodules.
mod request_worker;
mod settings_watch;
mod settings_writer;
mod state;
mod workers;

// Re-exported for `main` to build and run.
pub use state::{AppState, StartupSettings};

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
