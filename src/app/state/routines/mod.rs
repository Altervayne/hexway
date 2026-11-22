//! Quick commands and routines as the app runs them: what each step does,
//! resolved for running, the runner wired to the launcher and the chip, the
//! windows a step waits for and places, and the apps a step waits on.

// Submodules.
mod apps_wait;
mod placement;
pub(super) mod plan;
#[cfg(test)]
mod plan_tests;
pub(super) mod run;
mod run_trust;
pub(super) mod run_windows;
pub(super) mod window_plan;
