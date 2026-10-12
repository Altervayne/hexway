//! The status side's rules, pure std: which press and release open, switch
//! or close a status panel, when a watched window has done what it was
//! watched for, the status snapshot the workers fill, the volume by the
//! wheel, a media session's timeline and how long it stays on the bar, which
//! app a session belongs to, and the commands the workers serve.

// Submodules.
mod bar_status;
mod commands;
mod media_linger;
mod players;
mod snapshot;
mod timeline;
mod toggle_press;
mod watch_rules;
mod wheel_volume;

pub(in crate::app) use bar_status::{BarShows, bar_status, media_shown};
pub(in crate::app) use commands::{MediaCommand, SoundCommand, coalesce_media, coalesce_sound};
pub(in crate::app) use media_linger::{Linger, bar_session};
pub(in crate::app) use players::{current_token, player_matches, player_name};
pub(in crate::app) use snapshot::{
    Art, MediaSession, MediaState, MixerSession, SoundState, StatusSection, StatusSlot, StatusSnapshot, newer_than,
    next_epoch, publish_media, publish_sound, status_slot,
};
pub(in crate::app) use timeline::anchor_of;
pub(in crate::app) use toggle_press::{PanelToggle, PressEffect, ReleaseEffect};
pub(in crate::app) use watch_rules::{Listed, WATCH_LIMIT, Watch, WatchFired, WatchUntil};
pub(in crate::app) use wheel_volume::{
    GESTURE_PAUSE, WheelGesture, WheelOutcome, gesture_live, middle_click_mute, on_notches,
};
