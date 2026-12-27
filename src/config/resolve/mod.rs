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
mod glass;
mod locks;
mod look;
mod parts;
mod preset_looks;
mod reach;
mod sameness;
#[cfg(test)]
mod test_support;

// -- Crate Imports --
use super::config_file::{ConfigFile, LauncherConfig, MonitoringConfig};
use super::start::HotkeySetting;
use super::look::{EffectiveDock, LanguageSetting, PanelSide, SideItem};
use super::hives::EffectiveHives;
use super::ring::EffectiveRing;
use super::status::{
    CALENDAR_FILE_SLOTS, EffectiveMedia, EffectivePersonality, EffectiveQuickSettings, EffectiveQuiet, WORLD_CLOCK_SLOTS,
    WorldClock, WorldClockLayer,
};
use super::windows::EffectiveWindowList;
use super::lock_lines::LockLine;
use super::screens::{BarKey, HotkeyScreen, NewScreens};
use super::look::{
    LookLayer, MotionSetting,
    SettingKey,
};

pub use accent::{ClampedSeed, ThemeGround, ThemeRules};
pub use preset_looks::{preset_looks, set_by_hand};
#[cfg(test)]
pub use test_support::{RefusedAccent, resolve};
pub use bars::{EffectiveBar, ScreenFacts, profile_lineup};
pub use look::EffectiveLook;
pub use parts::BarPart;
pub use reach::{BarContext, NetFacts, StartNet, StartReach, start_reach, status_reachable};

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


// ######################
// # Effective settings #
// ######################

/// Everything the app runs on.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectiveSettings {
    pub look: EffectiveLook,
    /// The bars shown, in screen order: one per screen, two where its form is
    /// a dock.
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
    /// The side Start's side panel runs down, and what it holds, in order.
    pub start_side: PanelSide,
    pub start_side_items: Vec<SideItem>,
    /// The shell Terminal opens.
    pub start_terminal: crate::config::start::TerminalChoice,
    pub window_list: EffectiveWindowList,
    pub hives: EffectiveHives,
    /// Where Start sits on a dock, and the dock's magnification.
    pub dock: EffectiveDock,
    /// The quick ring's button, shape and size.
    pub ring: EffectiveRing,
    /// Each calendar file slot's path, `config.ini`'s over `settings.ini`'s.
    pub calendar_files: [Option<String>; CALENDAR_FILE_SLOTS],
    /// Whether the bar names the next event, and whether the calendar shows
    /// the agenda.
    pub calendar_next_event: bool,
    pub calendar_agenda: bool,
    /// The places the world clocks show, by slot.
    pub world_clocks: [Option<WorldClock>; WORLD_CLOCK_SLOTS],
    /// The cluster's icons, the volume's gestures, the mixer, the network's name,
    /// the Bluetooth guard, and the bar's media controls.
    pub quick_settings: EffectiveQuickSettings,
    pub media: EffectiveMedia,
    /// The living logo, the calm on energy saver and the startup reveal.
    pub personality: EffectivePersonality,
    /// Quiet mode while presenting, and its shortcut.
    pub quiet: EffectiveQuiet,
    /// The shortcut to the tray's keyboard panel.
    pub tray: crate::config::tray::EffectiveTray,
    /// The shortcut that opens the modules' history.
    pub history: crate::config::history_hotkey::EffectiveHistory,
    /// The apps that keep the Windows key while they are in front.
    pub keys: crate::config::keys::EffectiveKeys,
    pub updates: crate::config::update::EffectiveUpdates,
    /// The name and picture Start shows for the person.
    pub account: crate::config::account::EffectiveAccount,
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
    /// One line per accent the guard refused and per seed drawn held in
    /// its range, worded for its file.
    pub colour_reports: Vec<String>,
    /// The screen that keeps a bar because every bar resolved disabled.
    pub kept_bar_device_name: Option<String>,
    /// What the net did to keep Start reachable.
    pub net: StartNet,
}

// ###########
// # Resolve #
// ###########

/// Resolve the effective settings for `screens`, with what `context` knows
/// beyond them.
pub fn resolve_with(
    settings_look: &LookLayer,
    config_file: &ConfigFile,
    screens: &[ScreenFacts],
    context: BarContext,
    rules: ThemeRules,
) -> Resolved {
    let config_look = &config_file.look;
    let (look, colour_reports) =
        look::resolve_look(config_look, settings_look, rules, context.system_uses_light);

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
        alignment: window_list.alignment,
        config_look,
        new_screens,
        main_away: context.main_away,
    };
    let (mut screen_bars, kept_screen) = bars::resolve_bars(&inputs, config_file, screens);
    let dock = EffectiveDock::layered(&config_look.dock, &settings_look.dock);
    screen_bars.iter_mut().for_each(|bar| parts::settle_dock_form(bar, &dock));
    let start_hotkey = layered(
        config_look.start_hotkey,
        settings_look.start_hotkey,
        HotkeySetting::DEFAULT,
    );
    let net = context.net.map_or(StartNet::Clear, |facts| {
        reach::apply_net(&mut screen_bars, start_hotkey, &facts)
    });
    let bars = parts::shown_bars(&screen_bars, dock.start);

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
            start_side: layered(config_look.start_side, settings_look.start_side, PanelSide::default()),
            start_side_items: config_look
                .start_side_items
                .clone()
                .or_else(|| settings_look.start_side_items.clone())
                .unwrap_or_else(SideItem::default_items),
            start_terminal: config_look
                .start_terminal
                .clone()
                .or_else(|| settings_look.start_terminal.clone())
                .unwrap_or_default(),
            window_list,
            hives: EffectiveHives::layered(&config_look.hives, &settings_look.hives),
            dock,
            calendar_files: std::array::from_fn(|slot| {
                let file = |layer: &LookLayer| layer.calendar.files[slot].clone();
                file(config_look).or_else(|| file(settings_look))
            }),
            calendar_next_event: layered(
                config_look.calendar.next_event,
                settings_look.calendar.next_event,
                false,
            ),
            calendar_agenda: layered(config_look.calendar.agenda, settings_look.calendar.agenda, true),
            world_clocks: WorldClockLayer::layered(&config_look.world_clocks, &settings_look.world_clocks),
            quick_settings: EffectiveQuickSettings::layered(&config_look.quick_settings, &settings_look.quick_settings),
            media: EffectiveMedia::layered(&config_look.media, &settings_look.media),
            personality: EffectivePersonality::layered(&config_look.personality, &settings_look.personality),
            quiet: EffectiveQuiet::layered(&config_look.quiet, &settings_look.quiet),
            tray: crate::config::tray::EffectiveTray::layered(&config_look.tray, &settings_look.tray),
            ring: EffectiveRing::layered(&config_look.ring, &settings_look.ring),
            history: crate::config::history_hotkey::EffectiveHistory::layered(&config_look.history, &settings_look.history),
            updates: crate::config::update::EffectiveUpdates::layered(&config_look.updates, &settings_look.updates),
            keys: crate::config::keys::EffectiveKeys::layered(&config_look.keys, &settings_look.keys),
            account: crate::config::account::EffectiveAccount::layered(&config_look.account, &settings_look.account),
            locked_keys: SettingKey::ALL
                .into_iter()
                .filter(|key| config_look.sets(*key))
                .collect(),
            locks: config_file.locks.clone(),
            screen_locks: config_file.screen_locks.clone(),
        },
        colour_reports,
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
    use super::{EffectiveLook, Resolved, ScreenFacts, ThemeGround, ThemeRules, resolve};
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

    const PASSES: ThemeRules = ThemeRules::UNCHECKED;

    fn refuses_dark_accent(seed: AccentSeed, _: &ThemeGround) -> Result<(), AccentRefusal> {
        match seed {
            AccentSeed::Custom { red, green, blue }
                if u16::from(red) + u16::from(green) + u16::from(blue) < 200 =>
            {
                Err(AccentRefusal::TooFaint)
            }
            _ => Ok(()),
        }
    }

    const REFUSES_DARK: ThemeRules = ThemeRules {
        accent: refuses_dark_accent,
        ..ThemeRules::UNCHECKED
    };

    fn resolved(settings: &LookLayer, config_file: &ConfigFile) -> Resolved {
        resolve(settings, config_file, &screens(&[(FIRST, true)]), PASSES)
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
        let resolved = resolve(&settings, &config_file, &one_screen, REFUSES_DARK);
        assert_eq!(
            resolved.settings.look.accent,
            AccentSeed::Custom {
                red: 0x3C,
                green: 0xC4,
                blue: 0xD8
            }
        );
        assert_eq!(
            resolved.colour_reports,
            [
                "hexway: config.ini line 9: [colors] accent '#202020' is too faint to read on the \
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
            REFUSES_DARK,
        );
        assert_eq!(
            resolved.settings.look.accent,
            AccentSeed::Curated(CuratedAccent::Corridor)
        );
        assert!(resolved.colour_reports[0].starts_with("hexway: settings.ini line 4:"));
        assert!(resolved.colour_reports[0].ends_with("using corridor"));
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
        let bars = resolve(&settings, &config_file, &two_screens, PASSES)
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
            PASSES,
        );
        assert_eq!(one.settings.bars.len(), 1);
        assert_eq!(one.settings.bars[0].edge, DockEdge::Top);
        assert_eq!(one.kept_bar_device_name.as_deref(), Some(FIRST));

        let two_screens = screens(&[(FIRST, false), (SECOND, true)]);
        let two = resolve(&none_set, &disabled(&[FIRST, SECOND]), &two_screens, PASSES);
        assert_eq!(two.settings.bars.len(), 1);
        assert_eq!(two.settings.bars[0].screen_index, 1);

        let main_unplugged = [ScreenFacts {
            device_name: SECOND,
            is_main: false,
            is_primary: true,
            bar: None,
        }];
        let kept = resolve(&none_set, &disabled(&[SECOND]), &main_unplugged, PASSES);
        assert_eq!(kept.kept_bar_device_name.as_deref(), Some(SECOND));

        assert!(
            resolve(&none_set, &ConfigFile::default(), &[], PASSES)
                .settings
                .bars
                .is_empty()
        );
        let normal = resolve(
            &none_set,
            &ConfigFile::default(),
            &screens(&[(FIRST, true)]),
            PASSES,
        );
        assert_eq!(normal.kept_bar_device_name, None);
    }

    #[test]
    fn colour_seeds_layer_config_ini_then_settings_then_the_presets_own() {
        use crate::config::look::ColourSeeds;
        use crate::config::{HexColour, SurfaceSetting, UserPreset};
        let grey = |level: u8| HexColour {
            red: level,
            green: level,
            blue: level,
        };
        let seeds = |level: u8| ColourSeeds {
            surfaces: Some(SurfaceSetting::Custom(grey(level))),
            text: Some(grey(level + 1)),
            object_colors: Some(vec![grey(level + 2)]),
            ..ColourSeeds::default()
        };
        let layer = |level: Option<u8>| LookLayer {
            colour_seeds: level.map(seeds).unwrap_or_default(),
            ..LookLayer::default()
        };
        let with_preset = |settings: Option<u8>| LookLayer {
            user_preset: Some("p1".to_owned()),
            user_presets: vec![UserPreset {
                id: "p1".to_owned(),
                name: None,
                base: LookPreset::Corridor,
                look: layer(Some(0x30)),
            }],
            ..layer(settings)
        };
        let config = |level: Option<u8>| ConfigFile {
            look: layer(level),
            ..ConfigFile::default()
        };
        for (settings, config_file, winner) in [
            (with_preset(Some(0x20)), config(Some(0x10)), 0x10),
            (with_preset(Some(0x20)), config(None), 0x20),
            (with_preset(None), config(None), 0x30),
        ] {
            let look = look_of(&settings, &config_file);
            assert_eq!(look.surfaces, SurfaceSetting::Custom(grey(winner)), "{winner:#x}");
            assert_eq!(look.text, Some(grey(winner + 1)), "{winner:#x}");
            assert_eq!(look.object_colors, [grey(winner + 2)], "{winner:#x}");
        }
    }

    #[test]
    fn a_rows_own_accent_that_would_not_read_falls_to_the_corridor() {
        fn only_corridor(seed: AccentSeed, _: &ThemeGround) -> Result<(), AccentRefusal> {
            match seed {
                AccentSeed::Curated(CuratedAccent::Corridor) => Ok(()),
                _ => Err(AccentRefusal::TooFaint),
            }
        }
        let corridor = AccentSeed::Curated(CuratedAccent::Corridor);
        let preset = LookPreset::ALL
            .into_iter()
            .find(|preset| preset.row().accent != corridor)
            .expect("a preset with an accent of its own");
        let settings = LookLayer {
            preset: Some(preset),
            ..LookLayer::default()
        };
        let one_screen = screens(&[(FIRST, true)]);
        let passes = resolve(&settings, &ConfigFile::default(), &one_screen, PASSES);
        assert_eq!(passes.settings.look.accent, preset.row().accent, "{preset:?}");
        let rules = ThemeRules {
            accent: only_corridor,
            ..ThemeRules::UNCHECKED
        };
        let refused = resolve(&settings, &ConfigFile::default(), &one_screen, rules);
        assert_eq!(refused.settings.look.accent, corridor, "{preset:?}");
    }
}
