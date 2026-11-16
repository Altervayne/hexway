//! `[history]`: the shortcut that opens the modules' history, in its panel on
//! a bar that shows the History element or else in its window. None by
//! default, and screened as every Hexway shortcut is.

// -- Crate Imports --
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::look::LayerSource;
use crate::config::start::HotkeySetting;
use crate::config::values::{read_value, report_unknown_keys};

pub(in crate::config) const SECTION_HISTORY_HOTKEY: &str = "history";
pub(in crate::config) const KEY_HISTORY_HOTKEY: &str = "hotkey";

const HISTORY_KEYS: &[&str] = &[KEY_HISTORY_HOTKEY];

/// What one file says about the history's shortcut. An absent or invalid key
/// leaves its field `None`, and the resolver takes the next layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HistoryLayer {
    pub hotkey: Option<HotkeySetting>,
}

/// The history's shortcut: `config.ini` over `settings.ini` over the
/// default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectiveHistory {
    pub hotkey: HotkeySetting,
}

impl EffectiveHistory {
    pub const DEFAULT: EffectiveHistory = EffectiveHistory { hotkey: HotkeySetting::Off };

    pub(in crate::config) fn layered(config: &HistoryLayer, settings: &HistoryLayer) -> EffectiveHistory {
        EffectiveHistory { hotkey: config.hotkey.or(settings.hotkey).unwrap_or(EffectiveHistory::DEFAULT.hotkey) }
    }
}

/// Read the `[history]` section into a layer, reporting unknown keys and
/// invalid values.
pub(in crate::config) fn read_history_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut HistoryLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, HISTORY_KEYS, diagnostics);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or none".to_owned(),
        LayerSource::SettingsFile => "none".to_owned(),
    };
    layer.hotkey = read_value(section, KEY_HISTORY_HOTKEY, HotkeySetting::parse, fallback, diagnostics).map(|(value, _)| value);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EffectiveHistory, HistoryLayer};
    use crate::config::start::HotkeySetting;
    use crate::config::store_from_text;

    #[test]
    fn no_shortcut_by_default_and_config_ini_wins() {
        assert_eq!(EffectiveHistory::layered(&HistoryLayer::default(), &HistoryLayer::default()).hotkey, HotkeySetting::Off);
        let layer = store_from_text("[history]\nhotkey = ctrl+shift+h\n").look().history;
        let Some(HotkeySetting::Chord(chord)) = layer.hotkey else {
            panic!("the chord reads: {layer:?}");
        };
        let config = HistoryLayer { hotkey: Some(HotkeySetting::Off) };
        assert_eq!(EffectiveHistory::layered(&config, &layer).hotkey, HotkeySetting::Off, "config.ini wins");
        assert_eq!(EffectiveHistory::layered(&HistoryLayer::default(), &layer).hotkey, HotkeySetting::Chord(chord));
    }

    #[test]
    fn the_windows_key_and_nonsense_are_never_read_and_none_is() {
        for refused in ["win+h", "h", "sometimes"] {
            let layer = store_from_text(&format!("[history]\nhotkey = {refused}\n")).look().history;
            assert_eq!(layer.hotkey, None, "{refused}");
        }
        let none = store_from_text("[HISTORY]\nHOTKEY = none\n").look().history;
        assert_eq!(none.hotkey, Some(HotkeySetting::Off), "names ignore letter case");
    }
}
