//! The look choosing each preset would give, resolved as the look in use is:
//! what the files set by hand stays over it.

// -- Crate Imports --
use super::accent::ThemeRules;
use super::look::{EffectiveLook, resolve_look};
use crate::config::look::{LookLayer, LookPreset, LookStyle, SettingKey, UserPreset};

/// The keys a preset sets that a person sees, in the order they are named.
const PRESET_KEYS: [SettingKey; 13] = [
    SettingKey::Form,
    SettingKey::Style,
    SettingKey::BarStyle,
    SettingKey::StartStyle,
    SettingKey::Details,
    SettingKey::Material,
    SettingKey::LensColour,
    SettingKey::Accent,
    SettingKey::Surfaces,
    SettingKey::LightSurfaces,
    SettingKey::Text,
    SettingKey::LightText,
    SettingKey::Thickness,
];

/// The look each preset gives when it is chosen, the built-in ones then the
/// person's, in file order.
pub fn preset_looks(
    config_look: &LookLayer,
    settings_look: &LookLayer,
    rules: ThemeRules,
    system_uses_light: bool,
) -> Vec<EffectiveLook> {
    let mut config_look = config_look.clone();
    (config_look.preset, config_look.user_preset) = (None, None);
    let with = |preset: Option<LookPreset>, user: Option<&UserPreset>| {
        let mut settings_look = settings_look.clone();
        settings_look.preset = preset;
        settings_look.user_preset = user.map(|user| user.id.clone());
        // Choosing a preset that asks for glass takes out a standard style.
        let asks = user.is_some_and(|user| user.look.glass.style == Some(LookStyle::Glass));
        if asks && settings_look.glass.style == Some(LookStyle::Standard) {
            settings_look.glass.style = None;
        }
        resolve_look(&config_look, &settings_look, rules, system_uses_light).0
    };
    let built_in = LookPreset::ALL.into_iter().map(|preset| with(Some(preset), None));
    built_in.chain(settings_look.user_presets.iter().map(|user| with(None, Some(user)))).collect()
}

/// What a preset sets that `config.ini` or `settings.ini` sets already, and
/// that stays whichever is chosen; a glass's own keys only while it shows.
pub fn set_by_hand(config_look: &LookLayer, settings_look: &LookLayer, look: &EffectiveLook) -> Vec<SettingKey> {
    let set = |key: SettingKey| config_look.sets(key) || settings_look.sets(key);
    PRESET_KEYS
        .into_iter()
        .filter(|key| set(*key))
        .filter(|key| match key {
            SettingKey::Style => look.glass.is_on(),
            SettingKey::Material => look.glass.is_on(),
            SettingKey::LensColour => look.glass.shows_lens(),
            _ => true,
        })
        .collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{preset_looks, set_by_hand};
    use crate::config::look::{BarForm, BarStyle, LookPreset, SettingKey};
    use crate::config::{ConfigFile, ThemeRules, reload_config_file, resolve, store_from_text};

    const RULES: ThemeRules = ThemeRules::UNCHECKED;

    #[test]
    fn each_sample_is_the_look_its_preset_resolves_to_and_hand_set_choices_stay_in_it() {
        let own = "form = dock\nbar_style = console\n";
        let saved = "[preset.0a1b2c3d]\nname = Mine\nbase = mono\nform = islands\nsurfaces = graphite\n";
        let layer = |look: &str| store_from_text(&format!("[look]\n{look}{saved}")).look().clone();
        let samples = preset_looks(&Default::default(), &layer(&format!("preset = mono\n{own}")), RULES, false);
        let chosen = LookPreset::ALL.map(|preset| preset.token().to_owned());
        for (sample, preset) in samples.iter().zip(chosen.into_iter().chain(["preset.0a1b2c3d".to_owned()])) {
            let look = resolve(&layer(&format!("preset = {preset}\n{own}")), &ConfigFile::default(), &[], RULES).settings.look;
            assert_eq!(*sample, look, "{preset}");
            assert_eq!((sample.form, sample.bar_style), (BarForm::Dock, BarStyle::Console), "{preset}");
        }
        assert_eq!(samples.len(), LookPreset::ALL.len() + 1);
    }

    #[test]
    fn a_preset_config_ini_chooses_does_not_hide_the_others_and_its_other_keys_do_stay() {
        let config = reload_config_file(Some(b"[look]\npreset = mono\nform = dock\n")).expect("reads");
        let samples = preset_looks(&config.look, &Default::default(), RULES, false);
        assert_eq!(samples.iter().map(|look| look.preset).collect::<Vec<_>>(), LookPreset::ALL);
        assert!(samples.iter().all(|look| look.form == BarForm::Dock));
    }

    #[test]
    fn hangar_shows_the_dock_choosing_it_brings_also_over_the_older_one() {
        let form = |text: &str| preset_looks(&Default::default(), store_from_text(text).look(), RULES, false)[2].form;
        for used in ["dock", "hangar", "mono"] {
            assert_eq!(form(&format!("[look]\npreset = {used}\n")), BarForm::Dock, "{used} in use");
        }
        assert_eq!(form("[look]\npreset = dock\nform = docked\n"), BarForm::Docked, "set by hand it stays");
    }

    #[test]
    fn a_glass_preset_shows_glass_over_a_standard_style_written_before_it() {
        let text = "[look]\nstyle = standard\n[preset.0a1b2c3d]\nstyle = glass\n";
        let samples = preset_looks(&Default::default(), store_from_text(text).look(), RULES, false);
        assert!(samples.last().is_some_and(|look| look.glass.is_on()));
        assert!(!samples[0].glass.is_on());
    }

    #[test]
    fn the_keys_named_are_those_written_and_a_glass_s_own_only_while_it_shows() {
        let kept = |text: &str| {
            let store = store_from_text(text);
            let look = resolve(store.look(), &ConfigFile::default(), &[], RULES).settings.look;
            set_by_hand(&Default::default(), store.look(), &look)
        };
        assert_eq!(kept("[look]\npreset = bridge\nmotion = off\n"), []);
        assert_eq!(kept("[look]\nform = dock\n[colors]\naccent = ion\n"), [SettingKey::Form, SettingKey::Accent]);
        assert_eq!(kept("[look]\nstyle = standard\nmaterial = lens\nlens_colour = #112233\n"), []);
        assert_eq!(kept("[look]\nstyle = glass\nmaterial = smoked\nlens_colour = #112233\n"), [SettingKey::Style, SettingKey::Material]);
    }
}
