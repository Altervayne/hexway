//! The window list's logic, apart from any window: the model of tracked
//! windows, which app each belongs to, how a bar's slots are made from them,
//! what a click on a slot does, and which window is a routine step's.

// Submodules.
pub(super) mod app_lookup;
pub(super) mod app_menus;
pub(super) mod app_name;
pub(super) mod badge_rules;
pub(super) mod bar_place;
pub(super) mod calls;
#[cfg(test)]
mod calls_tests;
pub(super) mod click_net;
pub(super) mod click_trace;
pub(super) mod clicks;
pub(super) mod finish_rules;
pub(super) mod flyout_refresh;
pub(super) mod grouping;
pub(super) mod identity;
pub(super) mod launch_pending;
pub(super) mod matcher;
pub(super) mod menu_capture;
pub(super) mod model;
#[cfg(test)]
mod model_tests;
pub(super) mod own_fronts;
pub(super) mod peek_rules;
pub(super) mod pin_heal;
#[cfg(test)]
mod pin_heal_tests;
#[cfg(test)]
mod pin_heal_import_tests;
pub(super) mod pin_identity;
pub(super) mod pin_target;
#[cfg(test)]
mod pin_target_tests;
pub(super) mod preview_rules;
pub(super) mod program_cache;
pub(super) mod program_location;
pub(super) mod request_follow;
pub(super) mod restore_check;
pub(super) mod shared_order;
pub(super) mod slot_launch;
pub(super) mod squirrel;
pub(super) mod switch_rules;
pub(super) mod taskbar_marks;
pub(super) mod tracking_rules;
pub(super) mod tray_grant;
pub(super) mod win_number;
mod window_entry;
pub(super) mod window_icons;
