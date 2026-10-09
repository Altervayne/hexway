//! A row's words as the model makes them: its label (a hive's name for a
//! hive's hotkey), its help line, or the `config.ini` line that locks it, a
//! refusal under it, and whether it offers a reset. A locked row offers none:
//! its value is `config.ini`'s.

// -- Crate Imports --
use super::copy;
use super::model::SettingsModel;
use super::rows::{RowId, RowSpec};
use crate::config::SettingKey;
use crate::locale::{Catalog, LanguageReason, choose_language};
use crate::ui::copy::Phrase;

/// A row's words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) struct RowText {
    pub(in crate::ui) label: String,
    /// The help line, or the lock's line when `config.ini` sets the key.
    pub(in crate::ui) help: String,
    /// "Set in config.ini: [look] thickness = 40", when it is locked.
    pub(in crate::ui) lock: Option<String>,
    /// A refusal under the row, said in the critical colour.
    pub(in crate::ui) note: Option<String>,
    pub(in crate::ui) resettable: bool,
}

impl RowText {
    pub(in crate::ui) fn locked(&self) -> bool {
        self.lock.is_some()
    }
}

/// The words `spec`'s row shows, with `note` when it is the row's; while
/// its shortcut is `recording`, its help says how.
pub(in crate::ui) fn row_text(
    model: &SettingsModel,
    spec: RowSpec,
    note: Option<(RowId, &Phrase)>,
    recording: bool,
    catalog: &Catalog,
) -> RowText {
    let label = match (spec.id, spec.label) {
        (RowId::HiveHotkey(index), _) => model
            .hive_hotkeys
            .get(index)
            .map_or_else(String::new, |hive| hive.name.clone()),
        (_, Some(label)) => catalog.text(label).to_owned(),
        (_, None) => String::new(),
    };
    let lock = spec
        .key
        .filter(|key| model.settings.is_locked(*key))
        .map(|key| match model.settings.lock(key) {
            Some(line) => catalog.fill(copy::SET_IN_CONFIG_BY_LINE, [&line.text()]),
            None => catalog.text(copy::SET_IN_CONFIG).to_owned(),
        });
    let text = |key| catalog.text(key).to_owned();
    let help = match (&lock, spec.id) {
        (None, _) if recording => text(copy::RECORDING_HELP),
        (Some(_), RowId::Band) => band_lock(model, catalog),
        (Some(line), _) => line.clone(),
        (None, RowId::ConfigFile) if !model.config_file_exists => text(copy::NO_CONFIG_FILE),
        (None, RowId::Quit) if model.routine_running => text(copy::QUIT_HELP_ROUTINE_RUNNING),
        (None, RowId::Language) => language_help(model, catalog),
        (None, _) => spec.help.map(text).unwrap_or_default(),
    };
    let help = match (&lock, screen_lock_note(model, spec, catalog)) {
        (None, Some(note)) if help.is_empty() => note,
        (None, Some(note)) => catalog.fill(copy::THEN, [&help, &note]),
        _ => help,
    };
    let resettable = lock.is_none()
        && may_reset(spec)
        && spec
            .key
            .is_some_and(|key| model.away_from_default.contains(&key));
    RowText {
        label,
        help,
        lock,
        note: note
            .filter(|(row, _)| *row == spec.id)
            .map(|(_, words)| words.render(catalog)),
        resettable,
    }
}

/// The lines of the monitor sections that set `spec`'s key for a screen of
/// their own: the row still sets it for the other screens.
fn screen_lock_note(model: &SettingsModel, spec: RowSpec, catalog: &Catalog) -> Option<String> {
    let key = spec.key?;
    let lines: Vec<String> = model
        .bar_screens
        .iter()
        .filter(|screen| model.settings.is_locked_on_screen(key, screen))
        .filter_map(|screen| model.settings.screen_lock(key, screen))
        .map(|line| catalog.fill(copy::SET_IN_CONFIG_FOR_ONE_SCREEN, [&line.text()]))
        .collect();
    lines
        .into_iter()
        .reduce(|first, next| catalog.fill(copy::THEN, [&first, &next]))
}

/// Whether `spec`'s row can ever offer a reset: it writes a key of its own.
/// A details checkbox shares its key, and the custom accent shares the
/// accent's.
pub(in crate::ui) fn may_reset(spec: RowSpec) -> bool {
    spec.key.is_some() && !matches!(spec.id, RowId::Detail(_) | RowId::CustomAccent)
}

/// The band row's help while `config.ini` sets the band.
fn band_lock(model: &SettingsModel, catalog: &Catalog) -> String {
    match model.settings.lock(SettingKey::StartBand) {
        Some(line) => catalog.fill(copy::BAND_SET_IN_CONFIG_BY_LINE, [&line.text()]),
        None => catalog.text(copy::BAND_SET_IN_CONFIG).to_owned(),
    }
}

/// The Language row's help: what it is for, or that the language it names
/// has no translation and shows in English.
fn language_help(model: &SettingsModel, catalog: &Catalog) -> String {
    match model.settings.language.tag() {
        Some(tag)
            if choose_language(Some(tag), &[]).reason == LanguageReason::ChosenWithoutCatalog =>
        {
            catalog.fill(copy::LANGUAGE_CHOSEN_WITHOUT_CATALOG, [tag])
        }
        _ => copy::LANGUAGE
            .help
            .map(|help| catalog.text(help).to_owned())
            .unwrap_or_default(),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::row_text;
    use crate::config::reload_config_file;
    use crate::ui::settings::rows::{RowId, spec_of};
    use crate::ui::settings::test_model::{SCREEN, model_with};

    #[test]
    fn a_monitor_section_key_names_its_line_and_leaves_the_row_open() {
        let text = format!("[{SCREEN}]\nform = islands\n");
        let config = reload_config_file(Some(text.as_bytes())).expect("the file reads");
        let model = model_with(&config);
        let english = crate::locale::Catalog::english();
        let form = row_text(
            &model,
            spec_of(RowId::Form).expect("a row"),
            None,
            false,
            english,
        );
        assert!(!form.locked());
        assert!(form.help.contains("form = islands"), "{}", form.help);
        let width = row_text(
            &model,
            spec_of(RowId::Width).expect("a row"),
            None,
            false,
            english,
        );
        assert!(!width.help.contains("islands"));
    }
}
