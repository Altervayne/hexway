//! The `[hives]` keys: the mode a hive brings its windows forward in when it
//! names none, whether member buttons carry the hive's colour, whether
//! placement outlines show, and the "Put windows back" hotkey. Both files read
//! them through here.

// -- Crate Imports --
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::look::{LayerSource, parse_token};
use crate::config::start::HotkeySetting;
use crate::config::values::{parse_bool, read_value, report_unknown_keys};

pub(in crate::config) const SECTION_HIVES: &str = "hives";
pub(in crate::config) const KEY_DEFAULT_MODE: &str = "default_mode";
pub(in crate::config) const KEY_MEMBER_TABS: &str = "member_tabs";
pub(in crate::config) const KEY_OUTLINES: &str = "outlines";
pub(in crate::config) const KEY_PUT_BACK_HOTKEY: &str = "put_back_hotkey";

const HIVES_KEYS: &[&str] = &[
    KEY_DEFAULT_MODE,
    KEY_MEMBER_TABS,
    KEY_OUTLINES,
    KEY_PUT_BACK_HOTKEY,
];

// ##############
// # Vocabulary #
// ##############

/// What happens to the other windows when a hive comes forward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HiveMode {
    /// The other windows on the hive's screens minimize.
    OnlyThis,
    /// The members come on top; nothing else moves.
    OnTop,
}

impl HiveMode {
    const TOKENS: [(HiveMode, &'static str); 2] = [
        (HiveMode::OnlyThis, "only_this"),
        (HiveMode::OnTop, "on_top"),
    ];

    fn parse(raw_value: &str) -> Result<HiveMode, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "only_this or on_top")
    }
}

// #########
// # Layer #
// #########

/// What one file says about hives. An absent or invalid key leaves its field
/// `None`, and the resolver takes the next layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HivesLayer {
    pub default_mode: Option<HiveMode>,
    pub member_tabs: Option<bool>,
    pub outlines: Option<bool>,
    pub put_back_hotkey: Option<HotkeySetting>,
}

/// Read the `[hives]` section into a layer, reporting unknown keys and invalid
/// values.
pub(in crate::config) fn read_hives_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut HivesLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, HIVES_KEYS, diagnostics);
    let fallback = |default: &str| match source {
        LayerSource::ConfigFile => format!("settings.ini or {default}"),
        LayerSource::SettingsFile => default.to_owned(),
    };
    layer.default_mode = read_value(
        section,
        KEY_DEFAULT_MODE,
        HiveMode::parse,
        fallback("only_this"),
        diagnostics,
    )
    .map(|(value, _)| value);
    layer.member_tabs = read_value(
        section,
        KEY_MEMBER_TABS,
        parse_bool,
        fallback("on"),
        diagnostics,
    )
    .map(|(value, _)| value);
    layer.outlines = read_value(
        section,
        KEY_OUTLINES,
        parse_bool,
        fallback("on"),
        diagnostics,
    )
    .map(|(value, _)| value);
    layer.put_back_hotkey = read_value(
        section,
        KEY_PUT_BACK_HOTKEY,
        HotkeySetting::parse,
        fallback("none"),
        diagnostics,
    )
    .map(|(value, _)| value);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::HiveMode;
    use crate::config::store_from_text;

    #[test]
    fn the_keys_read_and_an_invalid_one_is_left_unset() {
        let store = store_from_text(
            "[hives]\ndefault_mode = on_top\noutlines = off\nput_back_hotkey = sideways\n",
        );
        let layer = store.look().hives;
        assert_eq!(layer.default_mode, Some(HiveMode::OnTop));
        assert_eq!(layer.outlines, Some(false));
        assert_eq!(layer.member_tabs, None);
        assert!(layer.put_back_hotkey.is_none());
    }
}
