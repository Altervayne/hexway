//! Replacing the Windows taskbar, apart from the app state that runs it:
//! taking its place and every way it comes back, as ordered steps over
//! hands a test can fake; the one owner of the hold, which gives the
//! taskbar back however Hexway ends; what a start does about a hold nobody
//! gave back; the trial and the cap on hiding it again; and the windowless
//! `--restore-shell`.

// Submodules.
mod band_check;
mod band_follow;
mod commands;
mod hold_look;
mod process_hands;
mod recovery;
mod restore_guard;
#[cfg(test)]
mod show_watch_tests;
mod trial;
mod way_back;
#[cfg(test)]
mod way_back_tests;
mod win_key_choice;
#[cfg(test)]
mod win_key_choice_tests;
#[cfg(test)]
mod win_key_write_tests;

pub(in crate::app) use band_check::{BandCheck, BandLook, band_matches};
pub(in crate::app) use band_follow::{BandFollow, BandStep};
pub use commands::restore_shell;
pub(in crate::app) use commands::{settle_record, this_installation};
pub(in crate::app) use process_hands::unix_now;
pub use recovery::Settled;
pub(in crate::app) use recovery::{may_take, may_take_by_itself, settle};
pub(in crate::app) use restore_guard::{HELD, Held, RestoreGuard, restore_held, restore_on_panic};
pub(in crate::app) use trial::{RehideStep, RehideWatch, TakeoverPhase, TrialStep};
pub(in crate::app) use hold_look::{HoldLook, bring_back, look_at_hold};
pub(in crate::app) use way_back::{ShellHands, WayBack, take_over};
pub(in crate::app) use win_key_choice::{KeyChoice, KeySwitch, keep_keys, key_switch, owner_of};
