//! One bar key, for locks and edits: which keys a bar layer has, the singleton
//! each inherits, and the names it is written under.

// -- Crate Imports --
use super::bar_keys::{KEY_CENTER, KEY_EDGE, KEY_ENABLED, KEY_END, KEY_PROFILE, KEY_START};
use super::pop_out_keys::{
    KEY_ATTENTION_REVEAL, KEY_CORRIDOR_ON_LINE, KEY_HIDDEN_LOOK, KEY_HIDE_DELAY,
    KEY_ISLANDS_REVEAL, KEY_KEEP_STATUS_VISIBLE, KEY_REVEAL_DELAY, KEY_VISIBILITY,
};
use crate::config::look::{KEY_FORM, KEY_THICKNESS, KEY_WIDTH, SettingKey};
use crate::config::windows::{KEY_ALIGNMENT, KEY_WINDOW_SCOPE};

// ############
// # Bar keys #
// ############

/// One bar key, for locks and edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarKey {
    Edge,
    Enabled,
    Form,
    Thickness,
    Width,
    WindowScope,
    Alignment,
    Profile,
    /// The three zone lists, which lock and change together.
    Zones,
    Visibility,
    RevealDelay,
    HideDelay,
    HiddenLook,
    CorridorOnLine,
    AttentionReveal,
    IslandsReveal,
    KeepStatusVisible,
}

impl BarKey {
    pub const ALL: [BarKey; 17] = [
        BarKey::Edge,
        BarKey::Enabled,
        BarKey::Form,
        BarKey::Thickness,
        BarKey::Width,
        BarKey::WindowScope,
        BarKey::Alignment,
        BarKey::Profile,
        BarKey::Zones,
        BarKey::Visibility,
        BarKey::RevealDelay,
        BarKey::HideDelay,
        BarKey::HiddenLook,
        BarKey::CorridorOnLine,
        BarKey::AttentionReveal,
        BarKey::IslandsReveal,
        BarKey::KeepStatusVisible,
    ];

    /// The bar key that inherits the singleton `key`, if one does.
    pub fn inheriting(key: SettingKey) -> Option<BarKey> {
        match key {
            SettingKey::Form => Some(BarKey::Form),
            SettingKey::Thickness => Some(BarKey::Thickness),
            SettingKey::Width => Some(BarKey::Width),
            SettingKey::WindowScope => Some(BarKey::WindowScope),
            SettingKey::WindowAlignment => Some(BarKey::Alignment),
            _ => None,
        }
    }

    /// The singleton this key inherits, if any.
    pub fn singleton(self) -> Option<SettingKey> {
        SettingKey::ALL
            .into_iter()
            .find(|setting| BarKey::inheriting(*setting) == Some(self))
    }

    /// The names the key is written under.
    pub(in crate::config) fn names(self) -> &'static [&'static str] {
        match self {
            BarKey::Edge => &[KEY_EDGE],
            BarKey::Enabled => &[KEY_ENABLED],
            BarKey::Form => &[KEY_FORM],
            BarKey::Thickness => &[KEY_THICKNESS],
            BarKey::Width => &[KEY_WIDTH],
            BarKey::WindowScope => &[KEY_WINDOW_SCOPE],
            BarKey::Alignment => &[KEY_ALIGNMENT],
            BarKey::Profile => &[KEY_PROFILE],
            BarKey::Zones => &[KEY_START, KEY_CENTER, KEY_END],
            BarKey::Visibility => &[KEY_VISIBILITY],
            BarKey::RevealDelay => &[KEY_REVEAL_DELAY],
            BarKey::HideDelay => &[KEY_HIDE_DELAY],
            BarKey::HiddenLook => &[KEY_HIDDEN_LOOK],
            BarKey::CorridorOnLine => &[KEY_CORRIDOR_ON_LINE],
            BarKey::AttentionReveal => &[KEY_ATTENTION_REVEAL],
            BarKey::IslandsReveal => &[KEY_ISLANDS_REVEAL],
            BarKey::KeepStatusVisible => &[KEY_KEEP_STATUS_VISIBLE],
        }
    }
}
