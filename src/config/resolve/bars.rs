//! Which screens get a bar, and the keys each bar resolves to. One bar per
//! screen, identified by its screen. Per key, a monitor section in
//! `config.ini` wins, then the `config.ini` singleton, then the screen's bar
//! record, then the `settings.ini` singleton, then the preset or the default.
//! A screen with no section and no record gets a bar when it is the main
//! screen, and otherwise as `[screens] new_screens` says, on the main bar's
//! edge; nothing is written for it. Main is the screen whose bar says
//! `profile = main`, else the screen that was primary at startup, else the
//! primary. Whatever the files say, a bar is kept while any screen is
//! connected, so Start is always reachable.

// -- Crate Imports --
use super::parts::{BarPart, DockStand};
use super::{EffectiveLook, clamp_thickness};
use crate::config::config_file::{ConfigFile, ScreenSection};
use crate::config::docking::DockEdge;
use crate::config::look::{BarForm, BarWidth, LookLayer};
use crate::config::screens::{
    BarLineup, BarModule, BarModules, BarProfile, BarRecord, NewScreens, PopOutSettings,
};
use crate::config::windows::{BarAlignment, WindowScope};

// ################
// # Screen facts #
// ################

/// What the resolver needs to know about one connected screen, as plain facts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScreenFacts<'a> {
    pub device_name: &'a str,
    /// The screen that was primary when Hexway started: Main unless a bar
    /// names another.
    pub is_main: bool,
    /// The primary screen now.
    pub is_primary: bool,
    /// The bar record of the screen record this screen matches.
    pub bar: Option<&'a BarRecord>,
}

/// One screen's bar, or one part of it, every key resolved and overrides
/// applied.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectiveBar {
    /// Into the screens the bars were resolved against. The screen and the
    /// part are the bar's identity: an edge change keeps the bar.
    pub screen_index: usize,
    pub part: BarPart,
    /// Whether the screen shows its bar.
    pub enabled: bool,
    pub edge: DockEdge,
    pub form: BarForm,
    /// The cross-axis size of a top or bottom bar, in DIPs.
    pub thickness_logical_pixels: f32,
    /// The size class of a left or right bar.
    pub width: BarWidth,
    /// Which windows the bar lists.
    pub window_scope: WindowScope,
    /// Where Start and the windows sit, as resolved; a side bar ignores it.
    pub alignment: BarAlignment,
    /// The content as chosen or derived; `same_as_main` on the main bar reads
    /// as `main`.
    pub profile: BarProfile,
    /// What the bar shows, zone by zone, in order.
    pub lineup: BarLineup,
    /// The bar is on the main screen.
    pub is_main: bool,
    /// The screen has a bar record of its own.
    pub recorded: bool,
    /// Whether it pops out, and how.
    pub pop_out: PopOutSettings,
    /// How a dock form's two parts stand; as [`DockStand::NONE`] on any other
    /// form.
    pub dock: DockStand,
}

/// What every bar shares: the effective look, the window list's scope and
/// alignment, and both files' singletons.
pub(super) struct BarInputs<'a> {
    pub(super) look: &'a EffectiveLook,
    pub(super) scope: WindowScope,
    pub(super) alignment: BarAlignment,
    pub(super) config_look: &'a LookLayer,
    pub(super) new_screens: NewScreens,
    /// A bar record names main on a screen not connected now.
    pub(super) main_away: bool,
}

/// What a named profile shows, each module in its home zone; `None` for one
/// that takes its modules from elsewhere.
pub fn profile_lineup(profile: BarProfile) -> Option<BarLineup> {
    let modules = match profile {
        BarProfile::Main => BarModules::of(&BarModule::ALL),
        BarProfile::Secondary => {
            BarModules::of(&[
                BarModule::StartButton,
                BarModule::Windows,
                BarModule::Clock,
                BarModule::History,
                BarModule::Bell,
            ])
        }
        BarProfile::Minimal => BarModules::of(&[BarModule::Windows, BarModule::Clock]),
        BarProfile::SameAsMain | BarProfile::Custom => return None,
    };
    Some(BarLineup::home(modules))
}

// ########
// # Bars #
// ########

/// One bar per screen, in screen order, each with whether it shows, and the
/// screen given a bar because every bar resolved disabled.
pub(super) fn resolve_bars(
    inputs: &BarInputs,
    config_file: &ConfigFile,
    screens: &[ScreenFacts],
) -> (Vec<EffectiveBar>, Option<usize>) {
    let sections: Vec<Option<&ScreenSection>> = screens
        .iter()
        .map(|screen| config_file.screen_section(screen.device_name))
        .collect();
    let (main, named) = main_screen(screens, &sections);
    // The screen standing in for a main screen not connected shows the main
    // bar's content until it returns, over what its own record says.
    let stands_in = inputs.main_away && !named;
    let layered_profile = |index: usize| {
        let section = sections[index].and_then(|section| section.keys.profile);
        let record = screens[index].bar.and_then(|bar| bar.keys.profile);
        let stand_in = (stands_in && main == Some(index)).then_some(BarProfile::Main);
        section.or(stand_in).or(record)
    };
    let main_edge = main.map_or(DockEdge::DEFAULT, |index| {
        written_edge(&sections, screens, index).unwrap_or(DockEdge::DEFAULT)
    });
    let main_lineup = main.map_or_else(
        || profile_lineup(BarProfile::Main).unwrap_or_default(),
        |index| content_of(index, layered_profile(index), &sections, screens, None).1,
    );

    let mut bars: Vec<EffectiveBar> = (0..screens.len())
        .map(|index| {
            let section = sections[index].map(|section| &section.keys);
            let record = screens[index].bar.map(|bar| &bar.keys);
            let is_main = main == Some(index);
            let enabled = section
                .and_then(|keys| keys.enabled)
                .or_else(|| record.and_then(|keys| keys.enabled))
                .unwrap_or(
                    is_main
                        || section.is_some()
                        || record.is_some()
                        || inputs.new_screens == NewScreens::Secondary,
                );
            let edge = written_edge(&sections, screens, index).unwrap_or(
                if is_main || section.is_some() {
                    DockEdge::DEFAULT
                } else {
                    main_edge
                },
            );
            let config_look = inputs.config_look;
            let mut profile = layered_profile(index);
            if profile == Some(BarProfile::Main) && !is_main {
                profile = Some(BarProfile::Secondary);
            }
            let (profile, lineup) = if is_main {
                content_of(index, profile, &sections, screens, None)
            } else {
                content_of(index, profile, &sections, screens, Some(main_lineup))
            };
            EffectiveBar {
                screen_index: index,
                part: BarPart::Whole,
                enabled,
                edge,
                form: section
                    .and_then(|keys| keys.form)
                    .or(config_look.form)
                    .or_else(|| record.and_then(|keys| keys.form))
                    .unwrap_or(inputs.look.form),
                thickness_logical_pixels: clamp_thickness(
                    section
                        .and_then(|keys| keys.thickness_logical_pixels)
                        .or(config_look.thickness_logical_pixels)
                        .or_else(|| record.and_then(|keys| keys.thickness_logical_pixels))
                        .unwrap_or(inputs.look.thickness_logical_pixels),
                ),
                width: section
                    .and_then(|keys| keys.width)
                    .or(config_look.width)
                    .or_else(|| record.and_then(|keys| keys.width))
                    .unwrap_or(inputs.look.width),
                window_scope: section
                    .and_then(|keys| keys.window_scope)
                    .or(config_look.window_list.scope)
                    .or_else(|| record.and_then(|keys| keys.window_scope))
                    .unwrap_or(inputs.scope),
                alignment: section
                    .and_then(|keys| keys.alignment)
                    .or(config_look.window_list.alignment)
                    .or_else(|| record.and_then(|keys| keys.alignment))
                    .unwrap_or(inputs.alignment),
                profile,
                lineup,
                is_main,
                recorded: record.is_some(),
                pop_out: section
                    .map(|keys| keys.pop_out)
                    .unwrap_or_default()
                    .over(record.map(|keys| keys.pop_out).unwrap_or_default()),
                dock: DockStand::NONE,
            }
        })
        .collect();
    if bars.iter().any(|bar| bar.enabled) || screens.is_empty() {
        return (bars, None);
    }
    let kept = main.unwrap_or(0);
    bars[kept].enabled = true;
    (bars, Some(kept))
}

/// The main screen: the first section naming `profile = main`, else the
/// first bar record doing so in file order, else the screen primary at
/// startup, else the primary now; and whether a section or a record named it.
fn main_screen(
    screens: &[ScreenFacts],
    sections: &[Option<&ScreenSection>],
) -> (Option<usize>, bool) {
    let named_by_section = sections.iter().position(|section| {
        section.is_some_and(|section| section.keys.profile == Some(BarProfile::Main))
    });
    let named_by_record = (0..screens.len())
        .filter(|index| {
            sections[*index].is_none_or(|section| section.keys.profile.is_none())
                && screens[*index]
                    .bar
                    .is_some_and(|bar| bar.keys.profile == Some(BarProfile::Main))
        })
        .min_by_key(|index| screens[*index].bar.map_or(usize::MAX, |bar| bar.order));
    let named = named_by_section.or(named_by_record);
    let main = named
        .or_else(|| screens.iter().position(|screen| screen.is_main))
        .or_else(|| screens.iter().position(|screen| screen.is_primary))
        .or((!screens.is_empty()).then_some(0));
    (main, named.is_some())
}

/// The edge a section or the bar record writes for a screen.
fn written_edge(
    sections: &[Option<&ScreenSection>],
    screens: &[ScreenFacts],
    index: usize,
) -> Option<DockEdge> {
    sections[index]
        .and_then(|section| section.keys.edge)
        .or_else(|| screens[index].bar.and_then(|bar| bar.keys.edge))
}

/// A bar's profile and lineup from the profile written for it, if any. A
/// bar that copies the main one takes `main_lineup`; the main bar itself
/// passes none, and reads `same_as_main` as `main`.
fn content_of(
    index: usize,
    written: Option<BarProfile>,
    sections: &[Option<&ScreenSection>],
    screens: &[ScreenFacts],
    main_lineup: Option<BarLineup>,
) -> (BarProfile, BarLineup) {
    let derived = if main_lineup.is_none() {
        BarProfile::Main
    } else {
        BarProfile::Secondary
    };
    let profile = match written {
        Some(BarProfile::SameAsMain) if main_lineup.is_none() => BarProfile::Main,
        Some(profile) => profile,
        None => derived,
    };
    let lineup = match profile {
        BarProfile::SameAsMain => main_lineup.unwrap_or_default(),
        BarProfile::Custom => sections[index]
            .and_then(|section| section.keys.zones.as_ref())
            .or_else(|| screens[index].bar.and_then(|bar| bar.keys.zones.as_ref()))
            .map(BarLineup::of_zones)
            .unwrap_or_default(),
        named => profile_lineup(named).unwrap_or_default(),
    };
    (profile, lineup)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::config_file::{ConfigFile, ScreenSection};
    use crate::config::docking::DockEdge;
    use crate::config::look::{BarForm, LookLayer};
    use crate::config::screens::{
        BarKeys, BarLineup, BarModule, BarProfile, BarRecord, BarVisibility, BarZones, NewScreens,
    };
    use crate::config::screens::parse_zone;
    use crate::config::{EffectiveBar, ScreenFacts, profile_lineup, resolve};

    const FIRST: &str = r"\.\DISPLAY1";
    const SECOND: &str = r"\.\DISPLAY2";

    fn record(keys: BarKeys, order: usize) -> BarRecord {
        BarRecord {
            id: format!("{order:08x}"),
            screen: format!("s{order}"),
            keys,
            order,
        }
    }

    fn facts<'a>(bars: [Option<&'a BarRecord>; 2]) -> [ScreenFacts<'a>; 2] {
        [
            ScreenFacts {
                device_name: FIRST,
                is_main: true,
                is_primary: true,
                bar: bars[0],
            },
            ScreenFacts {
                device_name: SECOND,
                bar: bars[1],
                ..ScreenFacts::default()
            },
        ]
    }

    fn bars(settings: &LookLayer, config: &ConfigFile, screens: &[ScreenFacts]) -> Vec<EffectiveBar> {
        resolve(settings, config, screens, crate::config::ThemeRules::UNCHECKED)
            .settings
            .screen_bars
    }

    fn section(device_name: &str, keys: BarKeys) -> ScreenSection {
        ScreenSection {
            device_name: device_name.to_owned(),
            keys,
        }
    }

    #[test]
    fn a_new_screen_gets_a_secondary_bar_on_the_main_edge_or_none() {
        let main = record(
            BarKeys {
                edge: Some(DockEdge::Left),
                ..BarKeys::default()
            },
            0,
        );
        let resolved = bars(&LookLayer::default(), &ConfigFile::default(), &facts([Some(&main), None]));
        assert_eq!((resolved[1].enabled, resolved[1].edge), (true, DockEdge::Left));
        assert_eq!(resolved[1].profile, BarProfile::Secondary);
        assert_eq!(
            Some(resolved[1].lineup),
            profile_lineup(BarProfile::Secondary)
        );
        assert!(resolved[0].is_main && !resolved[1].recorded);
        let none = LookLayer {
            new_screens: Some(NewScreens::Nothing),
            ..LookLayer::default()
        };
        let resolved = bars(&none, &ConfigFile::default(), &facts([None, None]));
        assert_eq!((resolved[0].enabled, resolved[1].enabled), (true, false));
    }

    #[test]
    fn each_key_takes_the_section_then_config_then_the_record_then_settings() {
        let keys = BarKeys {
            form: Some(BarForm::Islands),
            thickness_logical_pixels: Some(40.0),
            ..BarKeys::default()
        };
        let own = record(keys, 1);
        let screens = facts([None, Some(&own)]);
        let settings = LookLayer {
            form: Some(BarForm::Docked),
            thickness_logical_pixels: Some(32.0),
            ..LookLayer::default()
        };
        let resolved = bars(&settings, &ConfigFile::default(), &screens);
        assert_eq!(resolved[1].form, BarForm::Islands, "the record over settings.ini");
        assert_eq!(resolved[0].thickness_logical_pixels, 32.0);
        let config = ConfigFile {
            look: LookLayer {
                thickness_logical_pixels: Some(48.0),
                ..LookLayer::default()
            },
            screens: vec![section(
                SECOND,
                BarKeys {
                    form: Some(BarForm::Docked),
                    ..BarKeys::default()
                },
            )],
            ..ConfigFile::default()
        };
        let resolved = bars(&settings, &config, &screens);
        assert_eq!(resolved[1].form, BarForm::Docked, "the section over the record");
        assert_eq!(resolved[1].thickness_logical_pixels, 48.0, "config over the record");
    }

    #[test]
    fn a_record_shows_its_bar_and_config_wins_over_it_key_by_key() {
        let none = LookLayer {
            new_screens: Some(NewScreens::Nothing),
            ..LookLayer::default()
        };
        let own = record(BarKeys::default(), 1);
        let resolved = bars(&none, &ConfigFile::default(), &facts([None, Some(&own)]));
        assert!(resolved[1].enabled, "a screen with a record has its bar");
        let islands = record(
            BarKeys {
                form: Some(BarForm::Islands),
                ..BarKeys::default()
            },
            1,
        );
        let config = ConfigFile {
            look: LookLayer {
                form: Some(BarForm::Docked),
                ..LookLayer::default()
            },
            ..ConfigFile::default()
        };
        let resolved = bars(&LookLayer::default(), &config, &facts([None, Some(&islands)]));
        assert_eq!(resolved[1].form, BarForm::Docked, "config.ini's own key over the record");
        let mut popped_keys = BarKeys::default();
        popped_keys.pop_out.visibility = Some(BarVisibility::PopOut);
        popped_keys.pop_out.hide_delay_ms = Some(1000);
        let popped = record(popped_keys, 1);
        let mut section_keys = BarKeys::default();
        section_keys.pop_out.visibility = Some(BarVisibility::Always);
        let config = ConfigFile {
            screens: vec![section(SECOND, section_keys)],
            ..ConfigFile::default()
        };
        let resolved = bars(&LookLayer::default(), &config, &facts([None, Some(&popped)]));
        assert_eq!(resolved[1].pop_out.visibility, BarVisibility::Always, "the section first");
        assert_eq!(resolved[1].pop_out.hide_delay_ms, 1000, "then the record");
    }

    #[test]
    fn a_bar_naming_main_makes_its_screen_main_and_the_others_secondary() {
        let named = record(
            BarKeys {
                profile: Some(BarProfile::Main),
                ..BarKeys::default()
            },
            1,
        );
        let copy = record(
            BarKeys {
                profile: Some(BarProfile::Main),
                ..BarKeys::default()
            },
            0,
        );
        let resolved = bars(&LookLayer::default(), &ConfigFile::default(), &facts([None, Some(&named)]));
        assert!(resolved[1].is_main && !resolved[0].is_main);
        assert_eq!(resolved[0].profile, BarProfile::Secondary);
        let both = bars(
            &LookLayer::default(),
            &ConfigFile::default(),
            &facts([Some(&named), Some(&copy)]),
        );
        assert!(both[1].is_main, "the first in file order");
        assert_eq!(both[0].profile, BarProfile::Secondary);
    }

    #[test]
    fn a_copy_follows_the_main_bar_and_custom_reads_its_zones() {
        // A custom main bar written out of home order: the order is what shows.
        let zones = BarZones {
            start: parse_zone("clock, windows"),
            center: Vec::new(),
            end: parse_zone("date, start_button, date"),
        };
        let lineup = BarLineup::of_zones(&zones);
        let main = record(
            BarKeys {
                profile: Some(BarProfile::Custom),
                zones: Some(zones.clone()),
                ..BarKeys::default()
            },
            0,
        );
        let copy = record(
            BarKeys {
                profile: Some(BarProfile::SameAsMain),
                ..BarKeys::default()
            },
            1,
        );
        let resolved = bars(&LookLayer::default(), &ConfigFile::default(), &facts([Some(&main), Some(&copy)]));
        assert_eq!(resolved[0].lineup, lineup);
        assert_eq!(resolved[1].lineup, lineup);
        let start: Vec<BarModule> = resolved[0].lineup.start.iter().collect();
        assert_eq!(start, [BarModule::Clock, BarModule::Windows]);
        let end: Vec<BarModule> = resolved[0].lineup.end.iter().collect();
        assert_eq!(end, [BarModule::Date, BarModule::StartButton]);
        assert_eq!(resolved[1].profile, BarProfile::SameAsMain);
        let lone = record(
            BarKeys {
                profile: Some(BarProfile::SameAsMain),
                ..BarKeys::default()
            },
            0,
        );
        let resolved = bars(&LookLayer::default(), &ConfigFile::default(), &facts([Some(&lone), None]));
        assert_eq!(resolved[0].profile, BarProfile::Main, "never chains");
    }

    #[test]
    fn every_bar_off_keeps_the_main_one() {
        let off = BarKeys {
            enabled: Some(false),
            ..BarKeys::default()
        };
        let (first, second) = (record(off.clone(), 0), record(off, 1));
        let resolved = bars(
            &LookLayer::default(),
            &ConfigFile::default(),
            &facts([Some(&first), Some(&second)]),
        );
        assert_eq!((resolved[0].enabled, resolved[1].enabled), (true, false));
    }

    #[test]
    fn main_and_secondary_show_history_before_the_bell_and_a_written_list_is_left_alone() {
        let end = |profile| profile_lineup(profile).map(|lineup| lineup.end.iter().collect::<Vec<BarModule>>());
        let tail = [BarModule::History, BarModule::Bell];
        assert!(end(BarProfile::Main).is_some_and(|end| end.ends_with(&tail)));
        assert_eq!(end(BarProfile::Secondary), Some(vec![BarModule::Clock, BarModule::History, BarModule::Bell]));
        assert!(end(BarProfile::Minimal).is_some_and(|end| !end.contains(&BarModule::History)));
        let written = BarZones { start: Vec::new(), center: Vec::new(), end: parse_zone("clock, bell") };
        let custom = record(
            BarKeys { profile: Some(BarProfile::Custom), zones: Some(written.clone()), ..BarKeys::default() },
            0,
        );
        let resolved = bars(&LookLayer::default(), &ConfigFile::default(), &facts([Some(&custom), None]));
        assert!(!resolved[0].lineup.contains(BarModule::History), "a list already written does not gain it");
        assert_eq!(resolved[0].lineup, BarLineup::of_zones(&written));
    }
}
