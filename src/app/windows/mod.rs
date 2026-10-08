//! The window list's logic, apart from any window: the model of tracked
//! windows, which app each belongs to, how a bar's slots are made from them,
//! and what a click on a slot does.

// Submodules.
pub(super) mod app_lookup;
pub(super) mod bar_place;
pub(super) mod clicks;
pub(super) mod grouping;
pub(super) mod identity;
pub(super) mod menu_capture;
pub(super) mod model;
pub(super) mod request_follow;
pub(super) mod switch_rules;
pub(super) mod tracking_rules;
#[cfg(test)]
mod model_tests;
