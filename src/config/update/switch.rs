//! `[updates]`: whether Hexway looks for a newer version by itself. Off until
//! the person answers.

// -- Crate Imports --
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::look::LayerSource;
use crate::config::values::{parse_bool, read_value, report_unknown_keys};

pub(in crate::config) const SECTION_UPDATES: &str = "updates";
pub(in crate::config) const KEY_CHECK: &str = "check";

/// What one file says. `None` is no answer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UpdatesLayer {
    pub check: Option<bool>,
}

/// `config.ini` over `settings.ini` over off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectiveUpdates {
    pub check: bool,
}

impl EffectiveUpdates {
    pub(in crate::config) fn layered(config: &UpdatesLayer, settings: &UpdatesLayer) -> EffectiveUpdates {
        EffectiveUpdates { check: config.check.or(settings.check).unwrap_or(false) }
    }
}

pub(in crate::config) fn read_updates_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut UpdatesLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, &[KEY_CHECK], diagnostics);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or off",
        LayerSource::SettingsFile => "off",
    };
    layer.check = read_value(section, KEY_CHECK, parse_bool, fallback, diagnostics).map(|(on, _)| on);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EffectiveUpdates, UpdatesLayer};
    use crate::config::look::SettingKey;
    use crate::config::store_from_text;

    #[test]
    fn looking_is_off_until_answered_and_config_ini_wins() {
        let none = UpdatesLayer::default();
        assert!(!EffectiveUpdates::layered(&none, &none).check);
        let look = store_from_text("[updates]\ncheck = on\n").look().clone();
        assert_eq!(look.updates.check, Some(true));
        assert!(look.sets(SettingKey::LookForUpdates));
        assert!(EffectiveUpdates::layered(&none, &look.updates).check);
        assert!(!EffectiveUpdates::layered(&UpdatesLayer { check: Some(false) }, &look.updates).check);
        assert_eq!(store_from_text("[updates]\ncheck = maybe\n").look().updates, none);
        assert!(SettingKey::ALL.contains(&SettingKey::LookForUpdates));
    }
}
