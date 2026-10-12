//! `[quiet]`: whether Quiet mode turns on by itself while the person is
//! presenting, and the shortcut that turns Quiet mode on and off, none by
//! default and screened as every Hexway shortcut is. When Quiet mode or
//! Focus ends is not a setting: it is `state.ini`'s, on this PC alone.

// -- Crate Imports --
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::look::LayerSource;
use crate::config::start::HotkeySetting;
use crate::config::values::{parse_bool, read_value, report_unknown_keys};

pub(in crate::config) const SECTION_QUIET: &str = "quiet";
pub(in crate::config) const KEY_PRESENTING: &str = "presenting";
pub(in crate::config) const KEY_QUIET_HOTKEY: &str = "hotkey";

const QUIET_KEYS: &[&str] = &[KEY_PRESENTING, KEY_QUIET_HOTKEY];

/// What one file says about Quiet mode. An absent or invalid key leaves its
/// field `None`, and the resolver takes the next layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuietLayer {
    pub presenting: Option<bool>,
    pub hotkey: Option<HotkeySetting>,
}

/// Quiet mode's settings: `config.ini` over `settings.ini` over the
/// defaults, key by key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectiveQuiet {
    /// Quiet mode turns on while Windows says the person is presenting.
    pub presenting: bool,
    pub hotkey: HotkeySetting,
}

impl EffectiveQuiet {
    pub const DEFAULT: EffectiveQuiet = EffectiveQuiet {
        presenting: true,
        hotkey: HotkeySetting::Off,
    };

    pub(in crate::config) fn layered(config: &QuietLayer, settings: &QuietLayer) -> EffectiveQuiet {
        let default = EffectiveQuiet::DEFAULT;
        EffectiveQuiet {
            presenting: config.presenting.or(settings.presenting).unwrap_or(default.presenting),
            hotkey: config.hotkey.or(settings.hotkey).unwrap_or(default.hotkey),
        }
    }
}

/// Read the `[quiet]` section into a layer, reporting unknown keys and
/// invalid values.
pub(in crate::config) fn read_quiet_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut QuietLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, QUIET_KEYS, diagnostics);
    let fallback = |default: &str| match source {
        LayerSource::ConfigFile => format!("settings.ini or {default}"),
        LayerSource::SettingsFile => default.to_owned(),
    };
    layer.presenting =
        read_value(section, KEY_PRESENTING, parse_bool, fallback("on"), diagnostics).map(|(value, _)| value);
    layer.hotkey = read_value(section, KEY_QUIET_HOTKEY, HotkeySetting::parse, fallback("none"), diagnostics)
        .map(|(value, _)| value);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EffectiveQuiet, QuietLayer};
    use crate::config::start::HotkeySetting;
    use crate::config::store_from_text;

    #[test]
    fn presenting_is_on_and_no_shortcut_by_default_and_config_ini_wins() {
        assert_eq!(EffectiveQuiet::layered(&QuietLayer::default(), &QuietLayer::default()), EffectiveQuiet::DEFAULT);
        let default = EffectiveQuiet::layered(&QuietLayer::default(), &QuietLayer::default());
        assert!(default.presenting);
        assert_eq!(default.hotkey, HotkeySetting::Off);
        let layer = store_from_text("[quiet]\npresenting = off\nhotkey = ctrl+shift+q\nschedule = 18:00\n").look().quiet;
        assert_eq!(layer.presenting, Some(false));
        assert!(matches!(layer.hotkey, Some(HotkeySetting::Chord(_))));
        let config = QuietLayer { presenting: Some(true), ..QuietLayer::default() };
        let effective = EffectiveQuiet::layered(&config, &layer);
        assert!(effective.presenting, "config.ini wins");
        assert!(matches!(effective.hotkey, HotkeySetting::Chord(_)));
    }

    #[test]
    fn a_shortcut_with_the_windows_key_or_altgr_is_never_read() {
        for refused in ["win+q", "ctrl+alt+q", "maybe"] {
            let layer = store_from_text(&format!("[quiet]\nhotkey = {refused}\n")).look().quiet;
            assert_eq!(layer.hotkey, None, "{refused}");
        }
        let none = store_from_text("[quiet]\nhotkey = none\n").look().quiet;
        assert_eq!(none.hotkey, Some(HotkeySetting::Off));
    }
}
