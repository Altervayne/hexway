//! The bar keys: what one screen's bar is, read the same way from a
//! `[bar.<id>]` record and from a `config.ini` monitor section, so the two
//! can never disagree on a key's spelling or meaning. Every key is optional:
//! an absent or invalid one is left to the next layer. The content is a
//! profile, or with `custom` three zone lists of modules.

// -- Crate Imports --
use super::bar_modules::{BarZones, parse_zone};
use super::pop_out_keys::{
    KEY_ATTENTION_REVEAL, KEY_CORRIDOR_ON_LINE, KEY_HIDDEN_LOOK, KEY_HIDE_DELAY,
    KEY_ISLANDS_REVEAL, KEY_KEEP_STATUS_VISIBLE, KEY_REVEAL_DELAY, KEY_VISIBILITY, PopOutKeys,
    read_pop_out_keys,
};
use super::zone_report::report_zone_tokens;
use crate::config::diagnostic::Diagnostic;
use crate::config::docking::DockEdge;
use crate::config::ini::IniSection;
use crate::config::look::{
    BarForm, BarWidth, KEY_FORM, KEY_THICKNESS, KEY_WIDTH, SettingKey, read_thickness,
};
use crate::config::look::{parse_token, token_of};
use crate::config::values::{edge_name, parse_bool, parse_edge, read_value};
use crate::config::windows::{BarAlignment, KEY_ALIGNMENT, KEY_WINDOW_SCOPE, WindowScope};

pub(in crate::config) const KEY_EDGE: &str = "edge";
pub(in crate::config) const KEY_ENABLED: &str = "enabled";
pub(in crate::config) const KEY_PROFILE: &str = "profile";
pub(in crate::config) const KEY_START: &str = "start";
pub(in crate::config) const KEY_CENTER: &str = "center";
pub(in crate::config) const KEY_END: &str = "end";

/// Every key a bar layer knows.
pub(in crate::config) const BAR_KEYS: &[&str] = &[
    KEY_EDGE,
    KEY_ENABLED,
    KEY_FORM,
    KEY_THICKNESS,
    KEY_WIDTH,
    KEY_WINDOW_SCOPE,
    KEY_ALIGNMENT,
    KEY_PROFILE,
    KEY_START,
    KEY_CENTER,
    KEY_END,
    KEY_VISIBILITY,
    KEY_REVEAL_DELAY,
    KEY_HIDE_DELAY,
    KEY_HIDDEN_LOOK,
    KEY_CORRIDOR_ON_LINE,
    KEY_ATTENTION_REVEAL,
    KEY_ISLANDS_REVEAL,
    KEY_KEEP_STATUS_VISIBLE,
];

// ###########
// # Profile #
// ###########

/// What a bar shows, by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarProfile {
    /// Start, hives, the window list, system status, the clock and date.
    Main,
    /// Start, the window list and the time.
    Secondary,
    /// The window list and the time; no Start button.
    Minimal,
    /// Whatever the main screen's bar shows.
    SameAsMain,
    /// The record's own zone lists.
    Custom,
}

impl BarProfile {
    const TOKENS: [(BarProfile, &'static str); 5] = [
        (BarProfile::Main, "main"),
        (BarProfile::Secondary, "secondary"),
        (BarProfile::Minimal, "minimal"),
        (BarProfile::SameAsMain, "same_as_main"),
        (BarProfile::Custom, "custom"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<BarProfile, &'static str> {
        parse_token(
            raw_value,
            &Self::TOKENS,
            "main, secondary, minimal, same_as_main, or custom",
        )
    }
}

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

/// What one layer says about a bar: a bar record, or a monitor section.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BarKeys {
    pub edge: Option<DockEdge>,
    pub enabled: Option<bool>,
    pub form: Option<BarForm>,
    pub thickness_logical_pixels: Option<f32>,
    pub width: Option<BarWidth>,
    /// Which windows the bar lists, over `[window_list] scope`.
    pub window_scope: Option<WindowScope>,
    /// Where Start and the windows sit, over `[window_list] alignment`; kept
    /// on a side bar for when it comes back to a top or bottom edge.
    pub alignment: Option<BarAlignment>,
    pub profile: Option<BarProfile>,
    /// Read whenever any of `start`, `center` or `end` is written; used only
    /// with `profile = custom`.
    pub zones: Option<BarZones>,
    pub pop_out: PopOutKeys,
}

impl BarKeys {
    /// Whether this layer sets `key` with a valid value.
    pub fn sets(&self, key: BarKey) -> bool {
        match key {
            BarKey::Edge => self.edge.is_some(),
            BarKey::Enabled => self.enabled.is_some(),
            BarKey::Form => self.form.is_some(),
            BarKey::Thickness => self.thickness_logical_pixels.is_some(),
            BarKey::Width => self.width.is_some(),
            BarKey::WindowScope => self.window_scope.is_some(),
            BarKey::Alignment => self.alignment.is_some(),
            BarKey::Profile => self.profile.is_some(),
            BarKey::Zones => self.zones.is_some(),
            BarKey::Visibility => self.pop_out.visibility.is_some(),
            BarKey::RevealDelay => self.pop_out.reveal_delay_ms.is_some(),
            BarKey::HideDelay => self.pop_out.hide_delay_ms.is_some(),
            BarKey::HiddenLook => self.pop_out.hidden_look.is_some(),
            BarKey::CorridorOnLine => self.pop_out.corridor_on_line.is_some(),
            BarKey::AttentionReveal => self.pop_out.attention_reveal.is_some(),
            BarKey::IslandsReveal => self.pop_out.islands_reveal.is_some(),
            BarKey::KeepStatusVisible => self.pop_out.keep_status_visible.is_some(),
        }
    }
}

/// What applies in place of each invalid value, as a report names it.
pub(in crate::config) struct BarFallbacks {
    /// For the keys that inherit a singleton: form, thickness, width.
    pub(in crate::config) look: &'static str,
    pub(in crate::config) scope: &'static str,
    pub(in crate::config) alignment: &'static str,
    pub(in crate::config) profile: &'static str,
}

/// Read every bar key of `section`; the caller reports unknown keys.
pub(in crate::config) fn read_bar_keys(
    section: &IniSection,
    fallbacks: &BarFallbacks,
    diagnostics: &mut Vec<Diagnostic>,
) -> BarKeys {
    let zone = |key: &str| {
        section
            .entry(key)
            .filter(|entry| !entry.value.is_empty())
            .map(|entry| parse_zone(&entry.value))
    };
    let (start, center, end) = (zone(KEY_START), zone(KEY_CENTER), zone(KEY_END));
    let zones = (start.is_some() || center.is_some() || end.is_some()).then(|| BarZones {
        start: start.unwrap_or_default(),
        center: center.unwrap_or_default(),
        end: end.unwrap_or_default(),
    });
    if let Some(zones) = &zones {
        report_zone_tokens(section, zones, diagnostics);
    }
    BarKeys {
        edge: read_value(
            section,
            KEY_EDGE,
            parse_edge,
            edge_name(DockEdge::DEFAULT),
            diagnostics,
        )
        .map(|(edge, _)| edge),
        enabled: read_value(section, KEY_ENABLED, parse_bool, true, diagnostics)
            .map(|(enabled, _)| enabled),
        form: read_value(section, KEY_FORM, BarForm::parse, fallbacks.look, diagnostics)
            .map(|(form, _)| form),
        thickness_logical_pixels: read_thickness(section, KEY_THICKNESS, fallbacks.look, diagnostics),
        width: read_value(section, KEY_WIDTH, BarWidth::parse, fallbacks.look, diagnostics)
            .map(|(width, _)| width),
        window_scope: read_value(
            section,
            KEY_WINDOW_SCOPE,
            WindowScope::parse,
            fallbacks.scope,
            diagnostics,
        )
        .map(|(scope, _)| scope),
        alignment: read_value(section, KEY_ALIGNMENT, BarAlignment::parse, fallbacks.alignment, diagnostics)
            .map(|(alignment, _)| alignment),
        profile: read_value(
            section,
            KEY_PROFILE,
            BarProfile::parse,
            fallbacks.profile,
            diagnostics,
        )
        .map(|(profile, _)| profile),
        zones,
        pop_out: read_pop_out_keys(section, diagnostics),
    }
}
