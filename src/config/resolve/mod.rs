//! The resolver: what the app runs on, from `config.ini`, `settings.ini`, and
//! the presets. For every key, a valid `config.ini` value wins, then a valid
//! `settings.ini` value, then the effective preset's row; the preset itself is
//! layered the same way and ends at Corridor. Per-screen bar keys inherit from
//! the effective look after that overlay. Nothing here is ever written back,
//! and thickness is clamped here and only here.

// Submodules.
mod bars;

// -- Crate Imports --
use super::config_file::{ConfigFile, LauncherConfig, MonitoringConfig};
use super::diagnostic::{AccentRefusal, Diagnostic, DiagnosticKind, FilePolicy, report_lines};
use super::start::HotkeySetting;
use super::look::BandEntry;
use super::hives::EffectiveHives;
use super::windows::EffectiveWindowList;
use super::look::{
    AccentSeed, AccentSetting, BarForm, BarStyle, BarWidth, Details, SettingKey, LookLayer,
    LookPreset, SECTION_COLORS,
};

pub use bars::{EffectiveBar, ScreenFacts};

// ##########
// # Ranges #
// ##########

/// The thickness range an effective thickness is clamped into. A bar thinner
/// than the floor cannot show its labels and one past the ceiling would swallow
/// the desktop.
pub const MINIMUM_THICKNESS_LOGICAL_PIXELS: f32 = 16.0;
pub const MAXIMUM_THICKNESS_LOGICAL_PIXELS: f32 = 256.0;

/// A key from `config.ini`, else `settings.ini`, else its default.
fn layered<Value>(
    config_value: Option<Value>,
    settings_value: Option<Value>,
    default: Value,
) -> Value {
    config_value.or(settings_value).unwrap_or(default)
}

fn clamp_thickness(thickness: f32) -> f32 {
    thickness.clamp(
        MINIMUM_THICKNESS_LOGICAL_PIXELS,
        MAXIMUM_THICKNESS_LOGICAL_PIXELS,
    )
}

/// The renderer's verdict on a custom accent, injected by the app so `config`
/// names no render type.
pub type AccentGuard = fn(red: u8, green: u8, blue: u8) -> Result<(), AccentRefusal>;

// ######################
// # Effective settings #
// ######################

/// The look every bar and Start draw from.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectiveLook {
    pub preset: LookPreset,
    pub form: BarForm,
    pub bar_style: BarStyle,
    pub start_style: BarStyle,
    pub details: Details,
    pub accent: AccentSeed,
    pub thickness_logical_pixels: f32,
    pub width: BarWidth,
}

/// Everything the app runs on.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectiveSettings {
    pub look: EffectiveLook,
    pub bars: Vec<EffectiveBar>,
    pub launcher: LauncherConfig,
    pub monitoring: MonitoringConfig,
    pub start_hotkey: HotkeySetting,
    /// Whether drags outside Start's edit mode do nothing.
    pub start_lock_layout: bool,
    /// The chips on Start's band, in order.
    pub start_band: Vec<BandEntry>,
    pub window_list: EffectiveWindowList,
    pub hives: EffectiveHives,
    /// The look keys `config.ini` sets with a valid value.
    locked_keys: Vec<SettingKey>,
    /// Per monitor section, the look keys it sets for its own screen.
    screen_locked_keys: Vec<(String, Vec<SettingKey>)>,
}

impl EffectiveSettings {
    /// Whether `config.ini` holds a valid value for a look key, so a value set
    /// in the app for it would never show.
    pub fn is_locked(&self, key: SettingKey) -> bool {
        self.locked_keys.contains(&key)
    }

    /// Whether a value set in the app for a look key would never show on the
    /// screen named `device_name`: `config.ini` sets it for every screen, or that
    /// screen's own monitor section sets it.
    pub fn is_locked_on_screen(&self, key: SettingKey, device_name: &str) -> bool {
        self.is_locked(key)
            || self
                .screen_locked_keys
                .iter()
                .any(|(name, keys)| name.eq_ignore_ascii_case(device_name) && keys.contains(&key))
    }
}

/// The resolved settings and what resolving them reports.
#[derive(Debug)]
pub struct Resolved {
    pub settings: EffectiveSettings,
    /// One line per custom accent the guard refused, worded for its file.
    pub accent_reports: Vec<String>,
    /// The screen that keeps a bar because every bar resolved disabled.
    pub kept_bar_device_name: Option<String>,
}

// ###########
// # Resolve #
// ###########

/// Resolve the effective settings for `screens`.
pub fn resolve(
    settings_look: &LookLayer,
    config_file: &ConfigFile,
    screens: &[ScreenFacts],
    accent_guard: AccentGuard,
) -> Resolved {
    let config_look = &config_file.look;
    let preset = config_look
        .preset
        .or(settings_look.preset)
        .unwrap_or(LookPreset::DEFAULT);
    let row = preset.row();
    let (accent, accent_reports) = resolve_accent(
        config_look.accent,
        settings_look.accent,
        row.accent,
        accent_guard,
    );
    let look = EffectiveLook {
        preset,
        form: layered(config_look.form, settings_look.form, row.form),
        bar_style: layered(
            config_look.bar_style,
            settings_look.bar_style,
            row.bar_style,
        ),
        start_style: layered(
            config_look.start_style,
            settings_look.start_style,
            row.start_style,
        ),
        details: layered(config_look.details, settings_look.details, row.details),
        accent,
        thickness_logical_pixels: clamp_thickness(layered(
            config_look.thickness_logical_pixels,
            settings_look.thickness_logical_pixels,
            row.thickness_logical_pixels,
        )),
        width: layered(config_look.width, settings_look.width, BarWidth::DEFAULT),
    };

    let window_list =
        EffectiveWindowList::layered(&config_look.window_list, &settings_look.window_list);
    let (bars, kept_screen) = bars::resolve_bars(&look, config_file, screens);
    let locked_keys = SettingKey::ALL
        .into_iter()
        .filter(|key| config_look.sets(*key))
        .collect();
    let screen_locked_keys = config_file
        .screens
        .iter()
        .map(|section| {
            let keys = [
                (SettingKey::Form, section.form.is_some()),
                (SettingKey::Thickness, section.thickness_logical_pixels.is_some()),
                (SettingKey::Width, section.width.is_some()),
                (SettingKey::WindowScope, section.window_scope.is_some()),
            ]
            .into_iter()
            .filter_map(|(key, set)| set.then_some(key))
            .collect();
            (section.device_name.clone(), keys)
        })
        .collect();

    Resolved {
        settings: EffectiveSettings {
            look,
            bars,
            launcher: config_file.launcher.clone(),
            monitoring: config_file.monitoring.clone(),
            start_hotkey: layered(
                config_look.start_hotkey,
                settings_look.start_hotkey,
                HotkeySetting::DEFAULT,
            ),
            start_lock_layout: layered(
                config_look.start_lock_layout,
                settings_look.start_lock_layout,
                false,
            ),
            start_band: config_look
                .start_band
                .clone()
                .or_else(|| settings_look.start_band.clone())
                .unwrap_or_else(BandEntry::default_band),
            window_list,
            hives: EffectiveHives::layered(&config_look.hives, &settings_look.hives),
            locked_keys,
            screen_locked_keys,
        },
        accent_reports,
        kept_bar_device_name: kept_screen.map(|index| screens[index].device_name.to_owned()),
    }
}

/// The first accent that passes the guard, from `config.ini`, then
/// `settings.ini`, then the preset, with a report for each custom one refused.
/// Curated accents always pass.
fn resolve_accent(
    config_accent: Option<AccentSetting>,
    settings_accent: Option<AccentSetting>,
    preset_accent: AccentSeed,
    accent_guard: AccentGuard,
) -> (AccentSeed, Vec<String>) {
    let mut refused: Vec<(FilePolicy, AccentSetting, AccentRefusal)> = Vec::new();
    let mut chosen = preset_accent;
    for (policy, setting) in [
        (FilePolicy::ConfigFile, config_accent),
        (FilePolicy::SettingsFile, settings_accent),
    ] {
        let Some(setting) = setting else {
            continue;
        };
        let verdict = match setting.seed {
            AccentSeed::Curated(_) => Ok(()),
            AccentSeed::Custom { red, green, blue } => accent_guard(red, green, blue),
        };
        match verdict {
            Ok(()) => {
                chosen = setting.seed;
                break;
            }
            Err(reason) => refused.push((policy, setting, reason)),
        }
    }

    let used = chosen.canonical_text();
    let reports = refused
        .into_iter()
        .flat_map(|(policy, setting, reason)| {
            let diagnostic = Diagnostic::new(
                setting.line_number,
                DiagnosticKind::AccentRefused {
                    section: SECTION_COLORS.to_owned(),
                    key: SettingKey::Accent.name().to_owned(),
                    value: setting.seed.canonical_text(),
                    reason,
                    used: used.clone(),
                },
            );
            let file_name = match policy {
                FilePolicy::ConfigFile => "config.ini",
                FilePolicy::SettingsFile => "settings.ini",
            };
            report_lines(file_name, policy, vec![diagnostic])
        })
        .collect();
    (chosen, reports)
}

/// The line for a bar kept because every bar resolved disabled.
pub fn kept_bar_message(device_name: &str) -> String {
    format!(
        "hexway: every bar is disabled; Hexway keeps the bar on {device_name} so it can still \
         be reached"
    )
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EffectiveLook, Resolved, ScreenFacts, resolve};
    use crate::config::config_file::{ConfigFile, ScreenSection};
    use crate::config::diagnostic::AccentRefusal;
    use crate::config::docking::DockEdge;
    use crate::config::look::{
        AccentSeed, AccentSetting, BarForm, BarStyle, BarWidth, CuratedAccent, Details, SettingKey,
        LookLayer, LookPreset,
    };

    const FIRST: &str = r"\\.\DISPLAY1";
    const SECOND: &str = r"\\.\DISPLAY2";

    fn screens(names: &[(&'static str, bool)]) -> Vec<ScreenFacts<'static>> {
        names
            .iter()
            .map(|(device_name, is_main)| ScreenFacts {
                device_name,
                is_main: *is_main,
                is_primary: *is_main,
            })
            .collect()
    }

    fn passes(_: u8, _: u8, _: u8) -> Result<(), AccentRefusal> {
        Ok(())
    }

    fn refuses_dark(red: u8, green: u8, blue: u8) -> Result<(), AccentRefusal> {
        if u16::from(red) + u16::from(green) + u16::from(blue) < 200 {
            Err(AccentRefusal::TooDark)
        } else {
            Ok(())
        }
    }

    fn resolved(settings: &LookLayer, config_file: &ConfigFile) -> Resolved {
        resolve(settings, config_file, &screens(&[(FIRST, true)]), passes)
    }

    fn look_of(settings: &LookLayer, config_file: &ConfigFile) -> EffectiveLook {
        resolved(settings, config_file).settings.look
    }

    fn custom(red: u8, green: u8, blue: u8, line_number: usize) -> Option<AccentSetting> {
        Some(AccentSetting {
            seed: AccentSeed::Custom { red, green, blue },
            line_number,
        })
    }

    #[test]
    fn nothing_set_is_the_corridor_row() {
        let look = look_of(&LookLayer::default(), &ConfigFile::default());
        assert_eq!(look.preset, LookPreset::Corridor);
        assert_eq!(look.form, BarForm::Docked);
        assert_eq!(look.bar_style, BarStyle::Premium);
        assert_eq!(look.details, Details::ALL);
        assert_eq!(look.accent, AccentSeed::Curated(CuratedAccent::Corridor));
        assert_eq!(look.thickness_logical_pixels, 48.0);
        assert_eq!(look.width, BarWidth::Slim);
    }

    #[test]
    fn a_preset_alone_gives_its_whole_row_and_an_explicit_key_beats_it() {
        let bridge = LookLayer {
            preset: Some(LookPreset::Bridge),
            ..LookLayer::default()
        };
        let look = look_of(&bridge, &ConfigFile::default());
        assert_eq!(look.form, BarForm::Islands);
        assert_eq!(look.bar_style, BarStyle::Console);

        let hand_set = LookLayer {
            preset: Some(LookPreset::DeepSpace),
            form: Some(BarForm::Docked),
            ..LookLayer::default()
        };
        let look = look_of(&hand_set, &ConfigFile::default());
        assert_eq!(look.form, BarForm::Docked);
        assert_eq!(look.accent, AccentSeed::Curated(CuratedAccent::Ion));

        let mono = LookLayer {
            preset: Some(LookPreset::Mono),
            ..LookLayer::default()
        };
        assert_eq!(
            look_of(&mono, &ConfigFile::default()).thickness_logical_pixels,
            32.0
        );
    }

    #[test]
    fn config_beats_settings_beats_the_preset_key_by_key_and_locks_only_what_it_sets() {
        let settings = LookLayer {
            preset: Some(LookPreset::Dock),
            form: Some(BarForm::Islands),
            bar_style: Some(BarStyle::Console),
            thickness_logical_pixels: Some(44.0),
            ..LookLayer::default()
        };
        let config_file = ConfigFile {
            look: LookLayer {
                form: Some(BarForm::Docked),
                details: Some(Details::NONE),
                ..LookLayer::default()
            },
            ..ConfigFile::default()
        };
        let resolved = resolved(&settings, &config_file);
        let look = &resolved.settings.look;
        assert_eq!(look.preset, LookPreset::Dock);
        assert_eq!(look.form, BarForm::Docked);
        assert_eq!(look.bar_style, BarStyle::Console);
        assert_eq!(look.details, Details::NONE);
        assert_eq!(look.thickness_logical_pixels, 44.0);
        for (key, locked) in [
            (SettingKey::Form, true),
            (SettingKey::Details, true),
            (SettingKey::Preset, false),
            (SettingKey::BarStyle, false),
            (SettingKey::Accent, false),
        ] {
            assert_eq!(resolved.settings.is_locked(key), locked, "{key:?}");
        }
    }

    #[test]
    fn the_config_preset_beats_the_settings_preset() {
        let settings = LookLayer {
            preset: Some(LookPreset::Bridge),
            ..LookLayer::default()
        };
        let config_file = ConfigFile {
            look: LookLayer {
                preset: Some(LookPreset::Mono),
                ..LookLayer::default()
            },
            ..ConfigFile::default()
        };
        let resolved = resolved(&settings, &config_file);
        assert_eq!(resolved.settings.look.preset, LookPreset::Mono);
        assert_eq!(resolved.settings.look.form, BarForm::Docked);
        assert_eq!(resolved.settings.look.thickness_logical_pixels, 32.0);
        assert!(resolved.settings.is_locked(SettingKey::Preset));
    }

    #[test]
    fn a_screen_thickness_is_clamped_and_a_screen_key_locks_its_row_on_that_screen() {
        let config_file = ConfigFile {
            screens: vec![ScreenSection {
                thickness_logical_pixels: Some(300.0),
                form: Some(BarForm::Islands),
                ..ScreenSection::new(r"\\.\display1".to_owned())
            }],
            ..ConfigFile::default()
        };
        let settings = resolved(&LookLayer::default(), &config_file).settings;
        assert_eq!(settings.bars[0].thickness_logical_pixels, 256.0);
        assert_eq!(settings.bars[0].form, BarForm::Islands);
        assert!(!settings.is_locked(SettingKey::Form));
        assert!(settings.is_locked_on_screen(SettingKey::Form, FIRST));
        assert!(settings.is_locked_on_screen(SettingKey::Thickness, FIRST));
        assert!(!settings.is_locked_on_screen(SettingKey::BarStyle, FIRST));
        assert!(!settings.is_locked_on_screen(SettingKey::Form, SECOND));
    }

    #[test]
    fn thickness_is_clamped_in_the_effective_value() {
        let thick = LookLayer {
            thickness_logical_pixels: Some(300.0),
            ..LookLayer::default()
        };
        assert_eq!(
            look_of(&thick, &ConfigFile::default()).thickness_logical_pixels,
            256.0
        );
        let thin = LookLayer {
            thickness_logical_pixels: Some(-1.0),
            ..LookLayer::default()
        };
        assert_eq!(
            look_of(&thin, &ConfigFile::default()).thickness_logical_pixels,
            16.0
        );
    }

    #[test]
    fn a_refused_custom_accent_falls_to_the_next_layer_and_is_reported_in_its_file() {
        let settings = LookLayer {
            accent: custom(0x3C, 0xC4, 0xD8, 4),
            ..LookLayer::default()
        };
        let config_file = ConfigFile {
            look: LookLayer {
                accent: custom(0x20, 0x20, 0x20, 9),
                ..LookLayer::default()
            },
            ..ConfigFile::default()
        };
        let one_screen = screens(&[(FIRST, true)]);
        let resolved = resolve(&settings, &config_file, &one_screen, refuses_dark);
        assert_eq!(
            resolved.settings.look.accent,
            AccentSeed::Custom {
                red: 0x3C,
                green: 0xC4,
                blue: 0xD8
            }
        );
        assert_eq!(
            resolved.accent_reports,
            [
                "hexway: config.ini line 9: [colors] accent '#202020' is too dark to read on the \
              bar; using #3CC4D8"
            ]
        );

        let only_dark = LookLayer {
            accent: custom(0x20, 0x20, 0x20, 4),
            ..LookLayer::default()
        };
        let resolved = resolve(
            &only_dark,
            &ConfigFile::default(),
            &one_screen,
            refuses_dark,
        );
        assert_eq!(
            resolved.settings.look.accent,
            AccentSeed::Curated(CuratedAccent::Corridor)
        );
        assert!(resolved.accent_reports[0].starts_with("hexway: settings.ini line 4:"));
        assert!(resolved.accent_reports[0].ends_with("using corridor"));
    }

    #[test]
    fn bars_inherit_after_the_overlay_and_a_vertical_bar_keeps_its_width_class() {
        let config_file = ConfigFile {
            look: LookLayer {
                thickness_logical_pixels: Some(40.0),
                ..LookLayer::default()
            },
            screens: vec![ScreenSection {
                edge: Some(DockEdge::Left),
                form: Some(BarForm::Islands),
                width: Some(BarWidth::Wide),
                ..ScreenSection::new(r"\\.\display2".to_owned())
            }],
            ..ConfigFile::default()
        };
        let settings = LookLayer {
            thickness_logical_pixels: Some(48.0),
            ..LookLayer::default()
        };
        let two_screens = screens(&[(FIRST, true), (SECOND, false)]);
        let bars = resolve(&settings, &config_file, &two_screens, passes)
            .settings
            .bars;
        assert_eq!(bars.len(), 2);
        assert_eq!(bars[0].edge, DockEdge::Bottom);
        assert_eq!(bars[0].form, BarForm::Docked);
        assert_eq!(bars[0].thickness_logical_pixels, 40.0);
        assert_eq!(bars[1].screen_index, 1);
        assert_eq!(bars[1].edge, DockEdge::Left);
        assert_eq!(bars[1].form, BarForm::Islands);
        assert_eq!(bars[1].width, BarWidth::Wide);
    }

    #[test]
    fn every_bar_disabled_keeps_the_main_screen_else_the_primary() {
        let disabled = |names: &[&str]| ConfigFile {
            screens: names
                .iter()
                .map(|name| ScreenSection {
                    enabled: Some(false),
                    edge: Some(DockEdge::Top),
                    ..ScreenSection::new((*name).to_owned())
                })
                .collect(),
            ..ConfigFile::default()
        };
        let none_set = LookLayer::default();

        let one = resolve(
            &none_set,
            &disabled(&[FIRST]),
            &screens(&[(FIRST, true)]),
            passes,
        );
        assert_eq!(one.settings.bars.len(), 1);
        assert_eq!(one.settings.bars[0].edge, DockEdge::Top);
        assert_eq!(one.kept_bar_device_name.as_deref(), Some(FIRST));

        let two_screens = screens(&[(FIRST, false), (SECOND, true)]);
        let two = resolve(&none_set, &disabled(&[FIRST, SECOND]), &two_screens, passes);
        assert_eq!(two.settings.bars.len(), 1);
        assert_eq!(two.settings.bars[0].screen_index, 1);

        let main_unplugged = [ScreenFacts {
            device_name: SECOND,
            is_main: false,
            is_primary: true,
        }];
        let kept = resolve(&none_set, &disabled(&[SECOND]), &main_unplugged, passes);
        assert_eq!(kept.kept_bar_device_name.as_deref(), Some(SECOND));

        assert!(
            resolve(&none_set, &ConfigFile::default(), &[], passes)
                .settings
                .bars
                .is_empty()
        );
        let normal = resolve(
            &none_set,
            &ConfigFile::default(),
            &screens(&[(FIRST, true)]),
            passes,
        );
        assert_eq!(normal.kept_bar_device_name, None);
    }
}
