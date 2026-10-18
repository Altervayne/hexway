//! `[personality]`: whether the Hexway logo on the Start button shows no
//! internet, energy saver, Focus and Quiet mode (the key keeps
//! the name `living_mark`), whether Hexway's own motion goes calm while
//! energy saver is on, and whether the bars play their reveal when Hexway
//! starts. Display choices only: the stored `[look] motion` is never touched
//! by the calm.

// -- Crate Imports --
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::look::LayerSource;
use crate::config::values::{parse_bool, read_value, report_unknown_keys};

pub(in crate::config) const SECTION_PERSONALITY: &str = "personality";
pub(in crate::config) const KEY_LIVING_MARK: &str = "living_mark";
pub(in crate::config) const KEY_CALM_ON_SAVER: &str = "calm_on_saver";
pub(in crate::config) const KEY_STARTUP_REVEAL: &str = "startup_reveal";

const PERSONALITY_KEYS: &[&str] = &[KEY_LIVING_MARK, KEY_CALM_ON_SAVER, KEY_STARTUP_REVEAL];

/// What one file says about the personality switches. An absent or invalid
/// key leaves its field `None`, and the resolver takes the next layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PersonalityLayer {
    pub living_mark: Option<bool>,
    pub calm_on_saver: Option<bool>,
    pub startup_reveal: Option<bool>,
}

/// The personality switches: `config.ini` over `settings.ini` over the
/// defaults, key by key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectivePersonality {
    /// The logo's bar breaks with no internet and its brackets calm on
    /// energy saver.
    pub living_mark: bool,
    /// Hexway's motion stops while energy saver is on.
    pub calm_on_saver: bool,
    /// The bars play their reveal when Hexway starts.
    pub startup_reveal: bool,
}

impl EffectivePersonality {
    pub const DEFAULT: EffectivePersonality = EffectivePersonality {
        living_mark: true,
        calm_on_saver: true,
        startup_reveal: false,
    };

    pub(in crate::config) fn layered(config: &PersonalityLayer, settings: &PersonalityLayer) -> EffectivePersonality {
        let default = EffectivePersonality::DEFAULT;
        EffectivePersonality {
            living_mark: config.living_mark.or(settings.living_mark).unwrap_or(default.living_mark),
            calm_on_saver: config.calm_on_saver.or(settings.calm_on_saver).unwrap_or(default.calm_on_saver),
            startup_reveal: config.startup_reveal.or(settings.startup_reveal).unwrap_or(default.startup_reveal),
        }
    }
}

/// Read the `[personality]` section into a layer, reporting unknown keys and
/// invalid values.
pub(in crate::config) fn read_personality_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut PersonalityLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, PERSONALITY_KEYS, diagnostics);
    let flag = |key: &str, default: bool, diagnostics: &mut Vec<Diagnostic>| {
        let fallback = match (source, default) {
            (LayerSource::ConfigFile, true) => "settings.ini or on",
            (LayerSource::ConfigFile, false) => "settings.ini or off",
            (LayerSource::SettingsFile, true) => "on",
            (LayerSource::SettingsFile, false) => "off",
        };
        read_value(section, key, parse_bool, fallback, diagnostics).map(|(on, _)| on)
    };
    layer.living_mark = flag(KEY_LIVING_MARK, true, diagnostics);
    layer.calm_on_saver = flag(KEY_CALM_ON_SAVER, true, diagnostics);
    layer.startup_reveal = flag(KEY_STARTUP_REVEAL, false, diagnostics);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EffectivePersonality, PersonalityLayer};
    use crate::config::store_from_text;

    #[test]
    fn the_switches_default_on_but_the_reveal_and_config_ini_wins() {
        let defaults = EffectivePersonality::layered(&Default::default(), &Default::default());
        assert_eq!(defaults, EffectivePersonality::DEFAULT);
        assert!(defaults.living_mark && defaults.calm_on_saver && !defaults.startup_reveal);
        let text = "[personality]\nliving_mark = off\ncalm_on_saver = maybe\nstartup_reveal = on\nsparkle = on\n";
        let layer = store_from_text(text).look().personality;
        assert_eq!(layer.living_mark, Some(false));
        assert_eq!(layer.calm_on_saver, None);
        assert_eq!(layer.startup_reveal, Some(true));
        let config = PersonalityLayer {
            startup_reveal: Some(false),
            ..PersonalityLayer::default()
        };
        let effective = EffectivePersonality::layered(&config, &layer);
        assert!(!effective.living_mark && effective.calm_on_saver && !effective.startup_reveal);
    }
}
