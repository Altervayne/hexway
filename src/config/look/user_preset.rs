//! The person's own presets: `[preset.<id>]` records, each a stored copy of
//! a look (its name, the built-in preset it starts from, and any `[look]` or
//! `[colors]` key). `[look] preset = preset.<id>` chooses one; explicit keys
//! keep winning over it, and its base row fills what it leaves out. Saving
//! never chooses it, and deleting the chosen one takes the choice out in the
//! same step, so the built-in look applies again.

// -- Crate Imports --
use super::colors::object_colours_text;
use super::light_colors::KEY_MODE;
use super::look_keys::{COLORS_KEYS, LOOK_KEYS, LookLayer, SECTION_LOOK};
use super::look_readers::{read_colors_keys, read_look_keys};
use super::setting_key::SettingKey;
use super::vocabulary::LookPreset;
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::{IniDocument, IniSection};
use crate::config::records::{RecordClass, record_class_of};
use crate::config::resolve::EffectiveLook;
use crate::config::settings::{SettingsStore, StoreOperation};
use crate::config::start::{IdDrawer, IdSource, icon_text, is_record_id};
use crate::config::values::{non_empty_value, report_unknown_keys};

const KEY_NAME: &str = "name";
const KEY_BASE: &str = "base";
/// The class token, and what `[look] preset` says to choose one.
pub(in crate::config) const PRESET_PREFIX: &str = "preset.";

/// One of the person's presets.
#[derive(Clone, Debug, PartialEq)]
pub struct UserPreset {
    /// Its id, lower case.
    pub id: String,
    /// Its name; `None` when the record names none.
    pub name: Option<String>,
    /// The built-in preset it starts from.
    pub base: LookPreset,
    /// The look keys it sets.
    pub look: LookLayer,
}

/// The id a `[look] preset` value chooses, when it names a user preset.
pub(in crate::config) fn chosen_user_preset(value: &str) -> Option<String> {
    let id = value
        .get(..PRESET_PREFIX.len())
        .filter(|prefix| prefix.eq_ignore_ascii_case(PRESET_PREFIX))
        .map(|_| &value[PRESET_PREFIX.len()..])?;
    is_record_id(id).then(|| id.to_ascii_lowercase())
}

/// Every preset record of `document`, in file order.
pub(in crate::config) fn read_user_presets(
    document: &IniDocument,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<UserPreset> {
    document
        .sections()
        .iter()
        .filter(|section| record_class_of(&section.name) == Some(RecordClass::Preset))
        .filter_map(|section| read_user_preset(section, diagnostics))
        .collect()
}

fn read_user_preset(section: &IniSection, diagnostics: &mut Vec<Diagnostic>) -> Option<UserPreset> {
    let id = section.name.split_once('.').map(|(_, id)| id)?;
    if !is_record_id(id) {
        return None;
    }
    // A preset never sets the mode: a `mode` line in one is reported as
    // unknown and never read.
    let mut known: Vec<&str> = vec![KEY_NAME, KEY_BASE];
    known.extend(LOOK_KEYS.iter().filter(|key| **key != "preset"));
    known.extend(COLORS_KEYS.iter().filter(|key| **key != KEY_MODE));
    report_unknown_keys(section, &known, diagnostics);
    let mut look = LookLayer::default();
    read_look_keys(section, "the base preset", &mut look, diagnostics);
    read_colors_keys(section, "the base preset", &mut look, diagnostics);
    look.preset = None;
    look.user_preset = None;
    let base = non_empty_value(section, KEY_BASE)
        .and_then(|text| LookPreset::parse(&text).ok())
        .unwrap_or(LookPreset::DEFAULT);
    Some(UserPreset {
        id: id.to_ascii_lowercase(),
        name: non_empty_value(section, KEY_NAME),
        base,
        look,
    })
}

/// The keys a preset saved from `look` holds: every look and colour value it
/// shows, both grounds' surfaces and text among them, so the preset brings
/// that look back whatever changes later, and the styles that wait under
/// glass. Never the mode.
pub fn preset_entries(look: &EffectiveLook) -> Vec<(SettingKey, String)> {
    let mut entries = vec![
        (SettingKey::Form, look.form.token().to_owned()),
        (SettingKey::BarStyle, look.own_styles.bar.token().to_owned()),
        (SettingKey::StartStyle, look.own_styles.start.token().to_owned()),
        (SettingKey::Details, look.details.text(&[])),
        (
            SettingKey::Thickness,
            (look.thickness_logical_pixels.round() as u32).to_string(),
        ),
        (SettingKey::Accent, look.accent.canonical_text()),
        (SettingKey::Surfaces, look.surfaces.canonical_text()),
    ];
    if look.glass.is_on() {
        entries.push((SettingKey::Style, look.glass.style.token().to_owned()));
        entries.push((SettingKey::Material, look.glass.material.token().to_owned()));
    }
    if look.glass.shows_lens() {
        entries.push((SettingKey::LensColour, look.glass.lens_colour.canonical_text()));
    }
    if let Some(text) = look.text {
        entries.push((SettingKey::Text, text.canonical_text()));
    }
    entries.push((SettingKey::LightSurfaces, look.light_surfaces.canonical_text()));
    if let Some(text) = look.light_text {
        entries.push((SettingKey::LightText, text.canonical_text()));
    }
    if !look.object_colors.is_empty() {
        entries.push((SettingKey::ObjectColors, object_colours_text(&look.object_colors)));
    }
    let button = &look.start_button;
    entries.push((SettingKey::StartButton, button.mode.token().to_owned()));
    if let Some(icon) = &button.icon {
        entries.push((SettingKey::StartButtonIcon, icon_text(icon)));
    }
    if !button.underline {
        entries.push((SettingKey::StartButtonUnderline, "false".to_owned()));
    }
    entries
}

/// The operations that save `entries` as a new preset named `name` on
/// `base`, never choosing it. Returns its id with them.
pub fn save_preset(
    store: &SettingsStore,
    (name, base): (&str, LookPreset),
    entries: &[(SettingKey, String)],
    source: &mut dyn IdSource,
    held_ids: &[String],
) -> (String, Vec<StoreOperation>) {
    let id = IdDrawer::new(source, store.start().span_names(), held_ids).draw();
    let section = format!("{PRESET_PREFIX}{id}");
    let mut lines = vec![
        format!("[{section}]"),
        format!("{KEY_NAME} = {}", name.trim()),
        format!("{KEY_BASE} = {}", base.token()),
    ];
    lines.extend(entries.iter().map(|(key, value)| format!("{} = {value}", key.name())));
    let operation = StoreOperation::InsertRecord {
        section,
        lines,
        after: None,
    };
    (id, vec![operation])
}

/// The operation that names the preset `id` `name`.
pub fn rename_preset(id: &str, name: &str) -> Vec<StoreOperation> {
    vec![StoreOperation::SetKey {
        section: format!("{PRESET_PREFIX}{id}"),
        key: KEY_NAME.to_owned(),
        value: name.trim().to_owned(),
    }]
}

/// The operations that delete the preset `id`, and the choice of it when
/// `[look] preset` names it.
pub fn delete_preset(store: &SettingsStore, id: &str) -> Vec<StoreOperation> {
    let mut operations = vec![StoreOperation::RemoveRecord {
        section: format!("{PRESET_PREFIX}{id}"),
    }];
    if store.look().user_preset.as_deref() == Some(id) {
        operations.push(StoreOperation::RemoveKey {
            section: SECTION_LOOK.to_owned(),
            key: SettingKey::Preset.name().to_owned(),
        });
    }
    operations
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{chosen_user_preset, delete_preset, preset_entries, rename_preset};
    use crate::config::look::{BarForm, LookPreset};
    use crate::config::{ConfigFile, EffectiveLook, StoreOperation, ThemeRules, resolve, store_from_text};

    #[test]
    fn a_preset_record_reads_its_name_base_and_look_keys() {
        let store = store_from_text(
            "[look]\npreset = preset.0a1b2c3d\n\n[preset.0A1B2C3D]\nname = Night desk\nbase = dock\n\
             form = islands\naccent = #E6B83C\nsurfaces = void\nsparkle = yes\n",
        );
        assert_eq!(store.look().user_preset.as_deref(), Some("0a1b2c3d"));
        assert_eq!(store.look().preset, None);
        let presets = &store.look().user_presets;
        assert_eq!(presets.len(), 1);
        let preset = &presets[0];
        assert_eq!(preset.name.as_deref(), Some("Night desk"));
        assert_eq!(preset.base, LookPreset::Dock);
        assert_eq!(preset.look.form, Some(BarForm::Islands));
        assert!(preset.look.accent.is_some());
        assert!(preset.look.colour_seeds.surfaces.is_some());
        assert_eq!(chosen_user_preset("Preset.0A1B2C3D").as_deref(), Some("0a1b2c3d"));
        assert_eq!(chosen_user_preset("preset."), None);
        assert_eq!(chosen_user_preset("dock"), None);
    }

    #[test]
    fn a_saved_preset_holds_both_grounds_colours_and_never_the_mode() {
        use super::preset_entries;
        use crate::config::look::SettingKey;
        use crate::config::{ConfigFile, ThemeRules, resolve};
        let store = store_from_text("[colors]\nmode = light\nlight_text = #101010\n");
        let look = resolve(store.look(), &ConfigFile::default(), &[], ThemeRules::UNCHECKED).settings.look;
        let entries = preset_entries(&look);
        let value_of = |key: SettingKey| {
            entries.iter().find(|(held, _)| *held == key).map(|(_, value)| value.as_str())
        };
        assert_eq!(value_of(SettingKey::LightSurfaces), Some("parchment"));
        assert_eq!(value_of(SettingKey::LightText), Some("#101010"));
        assert_eq!(value_of(SettingKey::Surfaces), Some("warm"));
        assert_eq!(value_of(SettingKey::Mode), None);
    }

    #[test]
    fn a_mode_in_a_preset_record_is_reported_as_unknown_and_dropped() {
        let mut diagnostics = Vec::new();
        let text = "[preset.0a1b2c3d]\nname = Mine\nmode = light\nlight_surfaces = fog\n";
        let store = crate::config::settings::SettingsStore::from_bytes(Some(text.as_bytes()), &mut diagnostics)
            .expect("decodes");
        let preset = &store.look().user_presets[0];
        assert_eq!(preset.look.colour_mode, None);
        assert!(preset.look.colour_seeds.light_surfaces.is_some());
        let reports: Vec<String> = diagnostics.iter().map(ToString::to_string).collect();
        assert_eq!(reports.len(), 1, "{reports:?}");
        assert!(reports[0].contains("mode"), "{reports:?}");
    }

    #[test]
    fn deleting_the_chosen_preset_takes_the_choice_out_and_renaming_sets_its_name() {
        let store = store_from_text(
            "[look]\npreset = preset.0a1b2c3d\n\n[preset.0a1b2c3d]\nname = Mine\n",
        );
        let operations = delete_preset(&store, "0a1b2c3d");
        assert_eq!(operations.len(), 2);
        assert!(matches!(
            &operations[1],
            StoreOperation::RemoveKey { key, .. } if key == "preset"
        ));
        let other = store_from_text("[preset.0a1b2c3d]\nname = Mine\n");
        assert_eq!(delete_preset(&other, "0a1b2c3d").len(), 1);
        assert!(matches!(
            &rename_preset("0a1b2c3d", " Desk ")[0],
            StoreOperation::SetKey { value, .. } if value == "Desk"
        ));
    }

    #[test]
    fn a_preset_saved_from_each_built_in_one_brings_all_of_it_back() {
        let look = |text: &str| resolve(store_from_text(text).look(), &ConfigFile::default(), &[], ThemeRules::UNCHECKED).settings.look;
        for preset in LookPreset::ALL {
            let chosen = look(&format!("[look]\npreset = {}\n", preset.token()));
            let lines: String = preset_entries(&chosen).iter().map(|(key, value)| format!("{} = {value}\n", key.name())).collect();
            let base = preset.token();
            let again = look(&format!("[look]\npreset = preset.0a1b2c3d\n[preset.0a1b2c3d]\nbase = {base}\n{lines}"));
            assert_eq!(EffectiveLook { user_preset: None, ..again }, chosen, "{preset:?}");
        }
    }
}
