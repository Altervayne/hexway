//! Uninstalling Hexway: `hexway.exe --uninstall`, run before any window
//! exists, so it never meets a running Hexway as another launch would. It
//! asks every running Hexway to quit, puts the Windows taskbar back from the
//! record in its own process, clears the kept takeover, and removes what the
//! install placed, the Installed apps entry last; the person's settings stay
//! or go to the Recycle Bin, as they choose. The order lives apart from the
//! hands that carry it out, so it is tested without touching this PC.

// Submodules.
mod finisher;
mod install_links;
mod person_look;
mod program_names;
mod reporting_hands;
mod run;
#[cfg(test)]
pub(in crate::app) mod scratch_harness;
#[cfg(test)]
pub(in crate::app) mod scratch_uninstall;
mod spared_captures;
mod steps;
#[cfg(test)]
mod steps_tests;
mod system_hands;
mod taskbar_stops;
mod taskbar_words;
mod window;

pub use finisher::{FINISH_ARGUMENT, finish_uninstall};
pub use run::{uninstall, uninstall_this_copy};
pub(in crate::app) use run::{installed_program, installed_record, is_installed_copy};
pub(in crate::app) use system_hands::is_link;
pub use steps::{SettingsLeft, UninstallChoice, UninstallReport, UninstallStep, UninstallStop};
