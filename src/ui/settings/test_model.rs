//! A model for the settings window's tests: the defaults, resolved against
//! one screen, with no lock unless a `config.ini` is given.

// -- Crate Imports --
use super::model::SettingsModel;
use crate::config::{ConfigFile, LookLayer, ScreenFacts, resolve};

/// The one screen the tests resolve against.
pub(in crate::ui) const SCREEN: &str = r"\\.\DISPLAY1";

/// The model a fresh Hexway with no settings shows.
pub(in crate::ui) fn model() -> SettingsModel {
    model_with(&ConfigFile::default())
}

/// The model with `config_file` as the person's `config.ini`.
pub(in crate::ui) fn model_with(config_file: &ConfigFile) -> SettingsModel {
    let screens = [ScreenFacts {
        device_name: SCREEN,
        is_main: true,
        is_primary: true,
    }];
    let settings = resolve(&LookLayer::default(), config_file, &screens, |_, _, _| {
        Ok(())
    })
    .settings;
    SettingsModel {
        settings,
        away_from_default: Vec::new(),
        unread_details: Vec::new(),
        band: Vec::new(),
        band_choices: Vec::new(),
        hive_hotkeys: Vec::new(),
        save_refusal: None,
        config_file_exists: false,
        folders: Vec::new(),
        undo_label: None,
        redo_label: None,
        version: "0.1.0".to_owned(),
        routine_running: false,
        bar_screens: vec![SCREEN.to_owned()],
        windows_language: "English".to_owned(),
    }
}
