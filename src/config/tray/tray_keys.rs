//! `[tray]`: the shortcut that opens the tray's icons in a panel the
//! keyboard can use, none by default and screened as every Hexway shortcut
//! is. Win+B stays Windows'. Where each icon goes is not a key here: it is
//! the icon's own `[tray_icon.<id>]` record.

// -- Crate Imports --
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::look::LayerSource;
use crate::config::start::HotkeySetting;
use crate::config::values::{read_value, report_unknown_keys};

pub(in crate::config) const SECTION_TRAY: &str = "tray";
pub(in crate::config) const KEY_TRAY_HOTKEY: &str = "hotkey";

const TRAY_KEYS: &[&str] = &[KEY_TRAY_HOTKEY];

/// What one file says about the tray. An absent or invalid key leaves its
/// field `None`, and the resolver takes the next layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrayLayer {
    pub hotkey: Option<HotkeySetting>,
}

/// The tray's settings: `config.ini` over `settings.ini` over the defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectiveTray {
    pub hotkey: HotkeySetting,
}

impl EffectiveTray {
    pub const DEFAULT: EffectiveTray = EffectiveTray { hotkey: HotkeySetting::Off };

    pub(in crate::config) fn layered(config: &TrayLayer, settings: &TrayLayer) -> EffectiveTray {
        EffectiveTray { hotkey: config.hotkey.or(settings.hotkey).unwrap_or(EffectiveTray::DEFAULT.hotkey) }
    }
}

/// Read the `[tray]` section into a layer, reporting unknown keys and
/// invalid values.
pub(in crate::config) fn read_tray_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut TrayLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, TRAY_KEYS, diagnostics);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or none".to_owned(),
        LayerSource::SettingsFile => "none".to_owned(),
    };
    layer.hotkey = read_value(section, KEY_TRAY_HOTKEY, HotkeySetting::parse, fallback, diagnostics).map(|(value, _)| value);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EffectiveTray, TrayLayer};
    use crate::config::start::HotkeySetting;
    use crate::config::store_from_text;

    #[test]
    fn no_shortcut_by_default_and_config_ini_wins() {
        assert_eq!(EffectiveTray::layered(&TrayLayer::default(), &TrayLayer::default()).hotkey, HotkeySetting::Off);
        let layer = store_from_text("[tray]\nhotkey = ctrl+shift+b\nicons = all\n").look().tray;
        let Some(HotkeySetting::Chord(chord)) = layer.hotkey else {
            panic!("the chord reads: {layer:?}");
        };
        assert_eq!(HotkeySetting::parse("ctrl+shift+b"), Ok(HotkeySetting::Chord(chord)));
        let config = TrayLayer { hotkey: Some(HotkeySetting::Off) };
        assert_eq!(EffectiveTray::layered(&config, &layer).hotkey, HotkeySetting::Off, "config.ini wins");
        assert_eq!(EffectiveTray::layered(&TrayLayer::default(), &layer).hotkey, HotkeySetting::Chord(chord));
    }

    #[test]
    fn the_windows_key_altgr_and_nonsense_are_never_read_and_none_is() {
        for refused in ["win+b", "ctrl+alt+b", "b", "sometimes"] {
            let layer = store_from_text(&format!("[tray]\nhotkey = {refused}\n")).look().tray;
            assert_eq!(layer.hotkey, None, "{refused}");
        }
        let none = store_from_text("[TRAY]\nHOTKEY = none\n").look().tray;
        assert_eq!(none.hotkey, Some(HotkeySetting::Off), "names ignore letter case");
    }

    #[test]
    fn tray_is_a_section_of_its_own_in_both_files_and_its_records_stay_apart() {
        use crate::config::records::{RecordClass, record_class_of};
        assert_eq!(record_class_of("tray"), None, "the section is no record");
        assert_eq!(record_class_of("tray_icon.a"), Some(RecordClass::TrayIcon));
        let mut diagnostics = Vec::new();
        let store = crate::config::settings::SettingsStore::from_bytes(Some(b"[tray]\nhotkey = ctrl+shift+b\n"), &mut diagnostics)
            .expect("decodes");
        assert!(store.look().tray.hotkey.is_some());
        assert!(diagnostics.is_empty(), "[tray] is known to settings.ini: {diagnostics:?}");
    }
}
