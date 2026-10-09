//! A row's words as the model makes them: its label (a hive's name for a
//! hive's hotkey), its help line, or the `config.ini` line that locks it, a
//! refusal under it, and whether it offers a reset. A locked row offers none:
//! its value is `config.ini`'s.

// -- Crate Imports --
use super::copy;
use super::model::SettingsModel;
use super::rows::{RowId, RowSpec};
use crate::config::SettingKey;
use crate::ui::copy::Phrase;
use crate::ui::copy::fill;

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
) -> RowText {
    let label = match spec.id {
        RowId::HiveHotkey(index) => model
            .hive_hotkeys
            .get(index)
            .map_or_else(String::new, |hive| hive.name.clone()),
        _ => spec.label.to_owned(),
    };
    let lock = spec
        .key
        .filter(|key| model.settings.is_locked(*key))
        .map(|key| match model.settings.lock(key) {
            Some(line) => fill(copy::SET_IN_CONFIG_BY_LINE, &[("line", &line.text())]),
            None => copy::SET_IN_CONFIG.to_owned(),
        });
    let help = match (&lock, spec.id) {
        (None, _) if recording => copy::RECORDING_HELP.to_owned(),
        (Some(_), RowId::Band) => band_lock(model),
        (Some(line), _) => line.clone(),
        (None, RowId::ConfigFile) if !model.config_file_exists => copy::NO_CONFIG_FILE.to_owned(),
        (None, RowId::Quit) if model.routine_running => copy::QUIT_HELP_ROUTINE_RUNNING.to_owned(),
        (None, _) => spec.help.to_owned(),
    };
    let help = match (&lock, screen_lock_note(model, spec)) {
        (None, Some(note)) => Phrase::new(copy::THEN)
            .with("first", help)
            .with("next", note)
            .text(),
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
            .map(|(_, words)| words.text()),
        resettable,
    }
}

/// The lines of the monitor sections that set `spec`'s key for a screen of
/// their own: the row still sets it for the other screens.
fn screen_lock_note(model: &SettingsModel, spec: RowSpec) -> Option<String> {
    let key = spec.key?;
    let lines: Vec<String> = model
        .bar_screens
        .iter()
        .filter(|screen| model.settings.is_locked_on_screen(key, screen))
        .filter_map(|screen| model.settings.screen_lock(key, screen))
        .map(|line| {
            fill(
                copy::SET_IN_CONFIG_FOR_ONE_SCREEN,
                &[("line", &line.text())],
            )
        })
        .collect();
    (!lines.is_empty()).then(|| lines.join(" "))
}

/// Whether `spec`'s row can ever offer a reset: it writes a key of its own.
/// A details checkbox shares its key, and the custom accent shares the
/// accent's.
pub(in crate::ui) fn may_reset(spec: RowSpec) -> bool {
    spec.key.is_some() && !matches!(spec.id, RowId::Detail(_) | RowId::CustomAccent)
}

/// The band row's help while `config.ini` sets the band.
fn band_lock(model: &SettingsModel) -> String {
    match model.settings.lock(SettingKey::StartBand) {
        Some(line) => fill(copy::BAND_SET_IN_CONFIG_BY_LINE, &[("line", &line.text())]),
        None => copy::BAND_SET_IN_CONFIG.to_owned(),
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
        let form = row_text(&model, spec_of(RowId::Form).expect("a row"), None, false);
        assert!(!form.locked());
        assert!(form.help.contains("form = islands"), "{}", form.help);
        let width = row_text(&model, spec_of(RowId::Width).expect("a row"), None, false);
        assert!(!width.help.contains("islands"));
    }
}
