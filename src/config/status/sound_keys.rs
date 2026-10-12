//! `[quick_settings]`: which icons the status cluster shows, whether the
//! wheel over them and the media controls changes the volume, whether a
//! middle click there mutes, whether the panel offers the volume of each app,
//! whether it names the Wi-Fi network, whether turning Bluetooth off asks to
//! keep it off, and whether Hexway's indicators name the apps using the
//! microphone, the camera and the location. Only display and gesture
//! choices: Windows owns every level, device, network and radio, and no key
//! here ever holds one.

// -- Crate Imports --
use super::status_icons::{StatusIcons, read_status_icons};
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::look::LayerSource;
use crate::config::values::{parse_bool, read_value, report_unknown_keys};

pub(in crate::config) const SECTION_QUICK_SETTINGS: &str = "quick_settings";
pub(in crate::config) const KEY_ICONS: &str = "icons";
pub(in crate::config) const KEY_WHEEL: &str = "wheel";
pub(in crate::config) const KEY_MIDDLE_CLICK: &str = "middle_click";
pub(in crate::config) const KEY_MIXER: &str = "mixer";
pub(in crate::config) const KEY_NETWORK_NAME: &str = "network_name";
pub(in crate::config) const KEY_BLUETOOTH_GUARD: &str = "bluetooth_guard";
pub(in crate::config) const KEY_INDICATOR_APPS: &str = "indicator_apps";

const QUICK_SETTINGS_KEYS: &[&str] = &[
    KEY_ICONS,
    KEY_WHEEL,
    KEY_MIDDLE_CLICK,
    KEY_MIXER,
    KEY_NETWORK_NAME,
    KEY_BLUETOOTH_GUARD,
    KEY_INDICATOR_APPS,
];

/// What one file says about quick settings. An absent or invalid key leaves
/// its field `None`, and the resolver takes the next layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuickSettingsLayer {
    pub icons: Option<StatusIcons>,
    pub wheel: Option<bool>,
    pub middle_click: Option<bool>,
    pub mixer: Option<bool>,
    pub network_name: Option<bool>,
    pub bluetooth_guard: Option<bool>,
    pub indicator_apps: Option<bool>,
}

/// What quick settings run on: `config.ini` over `settings.ini` over the
/// defaults, key by key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectiveQuickSettings {
    /// The icons the cluster shows, where the machine has them.
    pub icons: StatusIcons,
    /// The wheel over the icons and the media controls changes the volume.
    pub wheel: bool,
    /// A middle click there mutes and unmutes.
    pub middle_click: bool,
    /// The panel offers each app's volume.
    pub mixer: bool,
    /// The panel and a Wide bar name the connected network.
    pub network_name: bool,
    /// Bluetooth turned off from Hexway turns back on unless kept off.
    pub bluetooth_guard: bool,
    /// The indicators name the apps using the microphone, the camera and
    /// the location.
    pub indicator_apps: bool,
}

impl EffectiveQuickSettings {
    pub const DEFAULT: EffectiveQuickSettings = EffectiveQuickSettings {
        icons: StatusIcons::ALL,
        wheel: true,
        middle_click: true,
        mixer: true,
        network_name: false,
        bluetooth_guard: true,
        indicator_apps: false,
    };

    pub(in crate::config) fn layered(
        config: &QuickSettingsLayer,
        settings: &QuickSettingsLayer,
    ) -> EffectiveQuickSettings {
        let default = EffectiveQuickSettings::DEFAULT;
        EffectiveQuickSettings {
            icons: config.icons.or(settings.icons).unwrap_or(default.icons),
            wheel: config.wheel.or(settings.wheel).unwrap_or(default.wheel),
            middle_click: config.middle_click.or(settings.middle_click).unwrap_or(default.middle_click),
            mixer: config.mixer.or(settings.mixer).unwrap_or(default.mixer),
            network_name: config.network_name.or(settings.network_name).unwrap_or(default.network_name),
            bluetooth_guard: config
                .bluetooth_guard
                .or(settings.bluetooth_guard)
                .unwrap_or(default.bluetooth_guard),
            indicator_apps: config.indicator_apps.or(settings.indicator_apps).unwrap_or(default.indicator_apps),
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
    layer.icons = read_status_icons(section, KEY_ICONS, diagnostics);
    let flag = |key: &str, default: bool, diagnostics: &mut Vec<Diagnostic>| {
        let fallback = match (source, default) {
            (LayerSource::ConfigFile, true) => "settings.ini or on",
            (LayerSource::ConfigFile, false) => "settings.ini or off",
            (LayerSource::SettingsFile, true) => "on",
            (LayerSource::SettingsFile, false) => "off",
        };
        read_value(section, key, parse_bool, fallback, diagnostics).map(|(on, _)| on)
    };
    layer.wheel = flag(KEY_WHEEL, true, diagnostics);
    layer.middle_click = flag(KEY_MIDDLE_CLICK, true, diagnostics);
    layer.mixer = flag(KEY_MIXER, true, diagnostics);
    layer.network_name = flag(KEY_NETWORK_NAME, false, diagnostics);
    layer.bluetooth_guard = flag(KEY_BLUETOOTH_GUARD, true, diagnostics);
    layer.indicator_apps = flag(KEY_INDICATOR_APPS, false, diagnostics);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::EffectiveQuickSettings;
    use crate::config::status::{StatusIcon, StatusIcons};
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

    #[test]
    fn the_icons_the_name_and_the_guard_read_with_their_own_defaults() {
        let defaults = EffectiveQuickSettings::layered(&Default::default(), &Default::default());
        assert_eq!(defaults, EffectiveQuickSettings::DEFAULT);
        assert!(!defaults.network_name && defaults.bluetooth_guard);
        assert_eq!(defaults.icons, StatusIcons::ALL);
        let text = "[quick_settings]\nicons = battery, network\nnetwork_name = yes\nbluetooth_guard = off\n";
        let layer = store_from_text(text).look().quick_settings;
        let effective = EffectiveQuickSettings::layered(&Default::default(), &layer);
        assert_eq!(effective.icons, StatusIcons::NONE.with(StatusIcon::Network).with(StatusIcon::Battery));
        assert!(effective.network_name && !effective.bluetooth_guard);
        let none = store_from_text("[quick_settings]\nicons = none\nnetwork_name = sometimes\n").look().quick_settings;
        assert_eq!(none.icons, Some(StatusIcons::NONE));
        assert_eq!(none.network_name, None, "an invalid flag reads as absent");
    }
}
