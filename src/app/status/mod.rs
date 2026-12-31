//! The status side's rules, pure std: which press and release open, switch
//! or close a status panel, when a watched window has done what it was
//! watched for, the status snapshot the workers fill, the volume by the
//! wheel, a media session's timeline and how long it stays on the bar, which
//! app a session belongs to, the commands the workers serve, the network,
//! the radios and the power as shown, a radio tile's wait for Windows, the
//! Bluetooth guard, what Hexway's indicators show, when the hover card
//! shows, and what the bell and a click over a shell surface do.

// Submodules.
mod bar_status;
mod bell_act;
mod card_timing;
mod commands;
mod indicators;
mod language_follow;
mod media_linger;
mod network_shown;
mod players;
mod power_shown;
mod radio_guard;
mod radio_toggle;
mod snapshot;
mod timeline;
mod toggle_press;
mod watch_rules;
mod wheel_volume;

pub(in crate::app) use bar_status::{BarShows, bar_status, media_shown};
pub(in crate::app) use bell_act::{BellAct, bell_act, focus_back_target, hands_focus_back};
pub(in crate::app) use card_timing::{CardBlockers, CardStep, CardTiming, TimerAsk};
pub(in crate::app) use commands::{MediaCommand, SoundCommand, coalesce_media, coalesce_sound};
#[cfg(test)]
pub(in crate::app) use indicators::DeviceUse;
pub(in crate::app) use indicators::{IndicatorsState, device_use, indicators_shown, language_shown, privacy_page};
pub(in crate::app) use language_follow::{LanguageDesk, LanguageLooks};
pub(in crate::app) use media_linger::{Linger, bar_session};
pub(in crate::app) use network_shown::{
    airplane_like, network_on_bar, network_shown, radio_kind, radio_shown,
};
pub(in crate::app) use players::{current_token, player_matches, player_name};
pub(in crate::app) use power_shown::{effective_motion, power_change, power_shown};
#[cfg(test)]
pub(in crate::app) use radio_guard::GUARD_TIME;
pub(in crate::app) use radio_guard::{BluetoothGuard, GuardStep, network_worker_wanted};
pub(in crate::app) use radio_toggle::{RadioToggles, refused_since};
pub(in crate::app) use snapshot::{
    Art, MediaSession, MediaState, MixerSession, NetworkState, SoundState, StatusSection, StatusSlot, StatusSnapshot,
    newer_than, next_epoch, publish_indicators, publish_media, publish_network, publish_sound, status_slot,
};
pub(in crate::app) use timeline::{anchor_of, follow_playback, hold_good, rebased, ticks_span};
pub(in crate::app) use toggle_press::{PanelToggle, PressEffect, ReleaseEffect};
pub(in crate::app) use watch_rules::{Listed, WATCH_LIMIT, Watch, WatchFired, WatchUntil};
pub(in crate::app) use wheel_volume::{
    GESTURE_PAUSE, WheelGesture, WheelOutcome, gesture_live, middle_click_mute, on_notches,
};
