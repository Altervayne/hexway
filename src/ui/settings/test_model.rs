//! A model for the settings window's tests: the defaults, resolved against
//! one screen, with no lock unless a `config.ini` is given.

// -- Crate Imports --
use super::model::{ScreenLine, SettingsModel};
use crate::config::{ConfigFile, LookLayer, ScreenBox, ScreenFacts, resolve};

/// The one screen the tests resolve against.
pub(in crate::ui) const SCREEN: &str = r"\\.\DISPLAY1";

/// The model a fresh Hexway with no settings shows.
pub(crate) fn model() -> SettingsModel {
    model_with(&ConfigFile::default())
}

/// The model with `config_file` as the person's `config.ini`.
pub(in crate::ui) fn model_with(config_file: &ConfigFile) -> SettingsModel {
    let screens = [ScreenFacts {
        device_name: SCREEN,
        is_main: true,
        is_primary: true,
        bar: None,
    }];
    let settings = resolve(&LookLayer::default(), config_file, &screens, crate::config::ThemeRules::UNCHECKED)
    .settings;
    SettingsModel {
        settings,
        away_from_default: Vec::new(),
        unread_details: Vec::new(),
        unread_icons: Vec::new(),
        band: Vec::new(),
        band_choices: Vec::new(),
        editor: crate::ui::settings::editor::EditorModel::default(),
        get_started: false,
        start_with_windows: Some(false),
        start_with_windows_other: false,
        start_seed: true,
        handover: None,
        user_presets: Vec::new(),
        preset_looks: Vec::new(),
        set_by_hand: Vec::new(),
        colours: Default::default(),
        hives: Vec::new(),
        export_review: None,
        import_preview: None,
        hive_hotkeys: vec![super::HiveHotkey {
            id: "evening".to_owned(),
            name: super::shortcut_list::sample_tests::LONG_HIVE.to_owned(),
            hotkey: crate::config::HotkeySetting::Off,
        }],
        shortcuts: super::ShortcutsModel::new(super::shortcut_list::sample_tests::sample_lines()),
        save_refusal: None,
        config_file_exists: false,
        settings_file_exists: true,
        folders: Vec::new(),
        undo_label: None,
        redo_label: None,
        screen_tools: Default::default(),
        modules: crate::ui::settings::ModulesModel::new(crate::config::ModuleSet::ALL, false, false),
        version: "1.0.0".to_owned(),
        routine_running: false,
        installed: false,
        licences: Default::default(),
        updates: None,
        bar_screens: vec![SCREEN.to_owned()],
        windows_language: "English".to_owned(),
        screens: Vec::new(),
        remembered: Vec::new(),
        calendar: Default::default(),
        taskbar: Default::default(),
        account: Default::default(),
        terminal: Default::default(),
        start_slice: None,
        magnify_rest: None,
        glass_solid: None,
        ring: Default::default(),
    }
}

/// The model with `count` screens side by side, each with the main screen's
/// bar and nothing written for it.
pub(in crate::ui) fn model_on_screens(config_file: &ConfigFile, count: usize) -> SettingsModel {
    let mut model = model_with(config_file);
    let bar = model.settings.screen_bars[0];
    model.screens = (0..count)
        .map(|index| ScreenLine {
            number: index + 1,
            device_name: format!(r"\\.\DISPLAY{}", index + 1),
            name: None,
            bounds: ScreenBox {
                left: index as i32 * 1920,
                top: 0,
                right: (index as i32 + 1) * 1920,
                bottom: 1080,
            },
            scale_percent: 100,
            bar,
            written: Default::default(),
            identifiable: true,
            taskbar_edges: Vec::new(),
            pop_out_refused: false,
            pop_out_kept_by_taskbar: false,
            net_shown: false,
            cannot_centre: false,
        })
        .collect();
    model
}
