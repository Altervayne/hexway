//! The resolver: what the app runs on, from `config.ini`, `settings.ini`, and
//! the presets. For every key, a valid `config.ini` value wins, then a valid
//! `settings.ini` value, then the effective preset's row; the preset itself is
//! layered the same way and ends at Corridor. Per-screen bar keys inherit from
//! the effective look after that overlay. Last, the net keeps Start
//! reachable (see `reach`). Nothing here is ever written back, and thickness
//! is clamped here and only here.

// -- Std Imports --
use std::time::Duration;

// Submodules.
mod accent;
mod bars;
mod defaults;
mod locks;
mod reach;
mod sameness;

// -- Crate Imports --
use super::config_file::{ConfigFile, LauncherConfig, MonitoringConfig};
use super::diagnostic::AccentRefusal;
use super::start::HotkeySetting;
use super::look::{BandEntry, LanguageSetting};
use super::hives::EffectiveHives;
use super::windows::EffectiveWindowList;
use super::lock_lines::LockLine;
use super::screens::{BarKey, HotkeyScreen, NewScreens};
use super::look::{
    AccentSeed, BarForm, BarStyle, BarWidth, Details, LookLayer, LookPreset, MotionSetting,
    SettingKey,
};

use accent::resolve_accent;
pub use bars::{EffectiveBar, ScreenFacts, profile_modules};
pub use reach::{BarContext, NetFacts, StartNet, StartReach, start_reach};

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
    /// Whether the clock shows seconds: a bar draws them, though no preset
    /// sets them.
    pub clock_seconds: bool,
}

/// Everything the app runs on.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectiveSettings {
    pub look: EffectiveLook,
    /// The bars shown, in screen order.
    pub bars: Vec<EffectiveBar>,
    /// Every connected screen's bar, shown or not, in screen order.
    pub screen_bars: Vec<EffectiveBar>,
    /// What a screen with no setup of its own gets.
    pub new_screens: NewScreens,
    pub launcher: LauncherConfig,
    pub monitoring: MonitoringConfig,
    pub start_hotkey: HotkeySetting,
    /// The screen the hotkey opens Start on.
    pub hotkey_screen: HotkeyScreen,
    /// Whether drags outside Start's edit mode do nothing.
    pub start_lock_layout: bool,
    /// The chips on Start's band, in order.
    pub start_band: Vec<BandEntry>,
    pub window_list: EffectiveWindowList,
    pub hives: EffectiveHives,
    /// How much Hexway animates.
    pub motion: MotionSetting,
    /// The language Hexway shows.
    pub language: LanguageSetting,
    /// The keys `config.ini` sets with a valid value, and the line behind
    /// each.
    locked_keys: Vec<SettingKey>,
    locks: Vec<LockLine>,
    /// The bar keys a monitor section locks on its own screen, by line.
    screen_locks: Vec<LockLine<BarKey>>,
}


/// The resolved settings and what resolving them reports.
#[derive(Debug)]
pub struct Resolved {
    pub settings: EffectiveSettings,
    /// One line per custom accent the guard refused, worded for its file.
    pub accent_reports: Vec<String>,
    /// The screen that keeps a bar because every bar resolved disabled.
    pub kept_bar_device_name: Option<String>,
    /// What the net did to keep Start reachable.
    pub net: StartNet,
}

// ###########
// # Resolve #
// ###########

/// Resolve the effective settings for `screens`, knowing nothing beyond
/// them and with no net.
#[cfg(test)]
pub fn resolve(
    settings_look: &LookLayer,
    config_file: &ConfigFile,
    screens: &[ScreenFacts],
    accent_guard: AccentGuard,
) -> Resolved {
    resolve_with(settings_look, config_file, screens, BarContext::default(), accent_guard)
}

/// Resolve the effective settings for `screens`, with what `context` knows
/// beyond them.
pub fn resolve_with(
    settings_look: &LookLayer,
    config_file: &ConfigFile,
    screens: &[ScreenFacts],
    context: BarContext,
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
        clock_seconds: layered(config_look.clock_seconds, settings_look.clock_seconds, false),
    };

    let window_list =
        EffectiveWindowList::layered(&config_look.window_list, &settings_look.window_list);
    let new_screens = layered(
        config_look.new_screens,
        settings_look.new_screens,
        NewScreens::default(),
    );
    let inputs = bars::BarInputs {
        look: &look,
        scope: window_list.scope,
        config_look,
        new_screens,
        main_away: context.main_away,
    };
    let (mut screen_bars, kept_screen) = bars::resolve_bars(&inputs, config_file, screens);
    let start_hotkey = layered(
        config_look.start_hotkey,
        settings_look.start_hotkey,
        HotkeySetting::DEFAULT,
    );
    let net = context.net.map_or(StartNet::Clear, |facts| {
        reach::apply_net(&mut screen_bars, start_hotkey, &facts)
    });
    let bars = screen_bars.iter().filter(|bar| bar.enabled).copied().collect();

    Resolved {
        settings: EffectiveSettings {
            look,
            bars,
            screen_bars,
            new_screens,
            launcher: config_file.launcher.clone(),
            monitoring: MonitoringConfig {
                sample_interval: Duration::from_millis(layered(
                    config_look.sample_interval,
                    settings_look.sample_interval,
                    MonitoringConfig::DEFAULT_SAMPLE_INTERVAL_MILLISECONDS,
                )),
            },
            motion: layered(config_look.motion, settings_look.motion, MotionSetting::DEFAULT),
            language: config_look
                .language
                .clone()
                .or_else(|| settings_look.language.clone())
                .unwrap_or_default(),
            start_hotkey,
            hotkey_screen: layered(
                config_look.start_hotkey_screen,
                settings_look.start_hotkey_screen,
                HotkeyScreen::default(),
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
            locked_keys: SettingKey::ALL
                .into_iter()
                .filter(|key| config_look.sets(*key))
                .collect(),
            locks: config_file.locks.clone(),
            screen_locks: config_file.screen_locks.clone(),
        },
        accent_reports,
        kept_bar_device_name: kept_screen.map(|index| screens[index].device_name.to_owned()),
        net,
    }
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
    use crate::config::screens::BarKeys;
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
                bar: None,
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
    fn a_screen_thickness_is_clamped_and_a_screen_key_locks_no_row_for_every_screen() {
        let config_file = ConfigFile {
            screens: vec![ScreenSection {
                device_name: r"\\.\display1".to_owned(),
                keys: BarKeys {
                    thickness_logical_pixels: Some(300.0),
                    form: Some(BarForm::Islands),
                    ..BarKeys::default()
                },
            }],
            ..ConfigFile::default()
        };
        let settings = resolved(&LookLayer::default(), &config_file).settings;
        assert_eq!(settings.bars[0].thickness_logical_pixels, 256.0);
        assert_eq!(settings.bars[0].form, BarForm::Islands);
        assert!(!settings.is_locked(SettingKey::Form));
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
                device_name: r"\\.\display2".to_owned(),
                keys: BarKeys {
                    edge: Some(DockEdge::Left),
                    form: Some(BarForm::Islands),
                    width: Some(BarWidth::Wide),
                    ..BarKeys::default()
                },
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
                    device_name: (*name).to_owned(),
                    keys: BarKeys {
                        enabled: Some(false),
                        edge: Some(DockEdge::Top),
                        ..BarKeys::default()
                    },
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
            bar: None,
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
