//! `[quick_settings]`: whether the wheel over the quick settings icons and
//! the media controls changes the volume, whether a middle click there mutes,
//! and whether the quick settings panel offers the volume of each app. Only
//! display and gesture choices: Windows owns every level and device, and no
//! key here ever holds one.

// -- Crate Imports --
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::look::LayerSource;
use crate::config::values::{parse_bool, read_value, report_unknown_keys};

pub(in crate::config) const SECTION_QUICK_SETTINGS: &str = "quick_settings";
pub(in crate::config) const KEY_WHEEL: &str = "wheel";
pub(in crate::config) const KEY_MIDDLE_CLICK: &str = "middle_click";
pub(in crate::config) const KEY_MIXER: &str = "mixer";

const QUICK_SETTINGS_KEYS: &[&str] = &[KEY_WHEEL, KEY_MIDDLE_CLICK, KEY_MIXER];

/// What one file says about quick settings. An absent or invalid key leaves
/// its field `None`, and the resolver takes the next layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuickSettingsLayer {
    pub wheel: Option<bool>,
    pub middle_click: Option<bool>,
    pub mixer: Option<bool>,
}

/// What quick settings run on: `config.ini` over `settings.ini` over the
/// defaults, key by key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectiveQuickSettings {
    /// The wheel over the icons and the media controls changes the volume.
    pub wheel: bool,
    /// A middle click there mutes and unmutes.
    pub middle_click: bool,
    /// The panel offers each app's volume.
    pub mixer: bool,
}

impl EffectiveQuickSettings {
    pub const DEFAULT: EffectiveQuickSettings = EffectiveQuickSettings {
        wheel: true,
        middle_click: true,
        mixer: true,
    };

    pub(in crate::config) fn layered(
        config: &QuickSettingsLayer,
        settings: &QuickSettingsLayer,
    ) -> EffectiveQuickSettings {
        let default = EffectiveQuickSettings::DEFAULT;
        EffectiveQuickSettings {
            wheel: config.wheel.or(settings.wheel).unwrap_or(default.wheel),
            middle_click: config.middle_click.or(settings.middle_click).unwrap_or(default.middle_click),
            mixer: config.mixer.or(settings.mixer).unwrap_or(default.mixer),
        }
    }
}

/// Read the `[quick_settings]` section into a layer, reporting unknown keys
/// and invalid values.
pub(in crate::config) fn read_quick_settings_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut QuickSettingsLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, QUICK_SETTINGS_KEYS, diagnostics);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or on",
        LayerSource::SettingsFile => "on",
    };
    let mut flag = |key: &str| read_value(section, key, parse_bool, fallback, diagnostics).map(|(on, _)| on);
    layer.wheel = flag(KEY_WHEEL);
    layer.middle_click = flag(KEY_MIDDLE_CLICK);
    layer.mixer = flag(KEY_MIXER);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::EffectiveQuickSettings;
    use crate::config::store_from_text;

    #[test]
    fn the_keys_read_from_either_file_and_an_invalid_one_keeps_its_default() {
        let store = store_from_text("[quick_settings]\nwheel = off\nmiddle_click = maybe\nmixer = no\n");
        let layer = store.look().quick_settings;
        assert_eq!(layer.wheel, Some(false));
        assert_eq!(layer.middle_click, None);
        assert_eq!(layer.mixer, Some(false));
        let effective = EffectiveQuickSettings::layered(&Default::default(), &layer);
        assert!(!effective.wheel && effective.middle_click && !effective.mixer);
        let locked = super::QuickSettingsLayer {
            wheel: Some(true),
            ..Default::default()
        };
        assert!(EffectiveQuickSettings::layered(&locked, &layer).wheel, "config.ini wins");
    }
}
