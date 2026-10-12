//! The status side's rules, pure std: which press and release open, switch
//! or close a status panel, and when a watched window has done what it was
//! watched for.

// Submodules.
mod toggle_press;
mod watch_rules;

pub(in crate::app) use toggle_press::{PanelToggle, PressEffect, ReleaseEffect};
pub(in crate::app) use watch_rules::{Listed, WATCH_LIMIT, Watch, WatchFired, WatchUntil};
