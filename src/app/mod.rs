//! Orchestration and owned state. Holds the application's top-level state and
//! wiring.

// Submodules.
mod state;

// Re-exported for `main` to build and run.
pub use state::AppState;
