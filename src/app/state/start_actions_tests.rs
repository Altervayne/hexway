//! The tests of `build_start_actions`: which look rows Start offers as
//! `config.ini` locks keys, for every screen or for one, and the actions that
//! ask first.

use super::start_actions::build_start_actions;
use crate::config::{
    BarForm, BarStyle, ConfigFile, EffectiveSettings, LookLayer, LookPreset, ScreenFacts,
    ScreenSection, resolve,
};

const FIRST: &str = r"\\.\DISPLAY1";
const SECOND: &str = r"\\.\DISPLAY2";

fn settings_for(config_file: &ConfigFile) -> EffectiveSettings {
    let screens = [
        ScreenFacts {
            device_name: FIRST,
            is_main: true,
            is_primary: true,
        },
        ScreenFacts {
            device_name: SECOND,
            is_main: false,
            is_primary: false,
        },
    ];
    resolve(&LookLayer::default(), config_file, &screens, |_, _, _| {
        Ok(())
    })
    .settings
}

fn labels(settings: &EffectiveSettings, screen: Option<&str>) -> Vec<String> {
    build_start_actions(settings, screen)
        .into_iter()
        .map(|item| item.label)
        .collect()
}

fn config_with_look(look: LookLayer) -> ConfigFile {
    ConfigFile {
        look,
        ..ConfigFile::default()
    }
}

#[test]
fn each_look_row_is_offered_unless_its_key_is_locked() {
    let presets = |shown: &[String]| {
        shown
            .iter()
            .filter(|label| label.starts_with("Look: "))
            .count()
    };
    let has = |shown: &[String], prefix: &str| shown.iter().any(|label| label.starts_with(prefix));
    let cases = [
        (LookLayer::default(), LookPreset::ALL.len(), true, true),
        (
            LookLayer {
                preset: Some(LookPreset::Bridge),
                ..LookLayer::default()
            },
            0,
            true,
            true,
        ),
        (
            LookLayer {
                form: Some(BarForm::Islands),
                ..LookLayer::default()
            },
            LookPreset::ALL.len(),
            false,
            true,
        ),
        (
            LookLayer {
                bar_style: Some(BarStyle::Console),
                ..LookLayer::default()
            },
            LookPreset::ALL.len(),
            true,
            false,
        ),
    ];
    for (look, preset_rows, form_row, style_row) in cases {
        let settings = settings_for(&config_with_look(look.clone()));
        for screen in [None, Some(FIRST)] {
            let shown = labels(&settings, screen);
            assert_eq!(presets(&shown), preset_rows, "{look:?}");
            assert_eq!(has(&shown, "Form: "), form_row, "{look:?}");
            assert_eq!(has(&shown, "Style: "), style_row, "{look:?}");
            assert!(shown.contains(&"Lock".to_owned()));
        }
    }
}

#[test]
fn a_switch_row_offers_the_other_value() {
    let settings = settings_for(&ConfigFile::default());
    let shown = labels(&settings, None);
    assert!(shown.contains(&"Form: Islands".to_owned()));
    assert!(shown.contains(&"Style: Console".to_owned()));
}

#[test]
fn a_screen_form_hides_the_form_row_on_that_screen_only() {
    let config_file = ConfigFile {
        screens: vec![ScreenSection {
            form: Some(BarForm::Islands),
            ..ScreenSection::new(FIRST.to_owned())
        }],
        ..ConfigFile::default()
    };
    let settings = settings_for(&config_file);
    let has_form = |screen| {
        labels(&settings, screen)
            .iter()
            .any(|label| label.starts_with("Form: "))
    };
    assert!(!has_form(Some(FIRST)));
    assert!(has_form(Some(SECOND)));
    assert!(has_form(None));
}

#[test]
fn signing_out_restarting_and_shutting_down_ask_first() {
    let settings = settings_for(&ConfigFile::default());
    let asks: Vec<String> = build_start_actions(&settings, None)
        .into_iter()
        .filter(|entry| entry.confirm.is_some())
        .map(|entry| entry.label)
        .collect();
    assert_eq!(asks, ["Sign out", "Restart", "Shut down"]);
}
