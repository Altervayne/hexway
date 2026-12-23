//! The tests of `plan_bars`: which bars stay, go, and are built as screens and
//! settings change, against bars resolved the way the app resolves them.

use super::bar_plan::{BarFate, ExistingBar, plan_bars};
use super::screens::KnownScreen;
use crate::config::{
    BarPart, ConfigFile, ConnectedScreen, DockEdge, EffectiveBar, LookLayer, ScreenFacts, ScreenSection,
    resolve,
};
use crate::platform::{Monitor, ScreenRectangle};

pub(super) const FIRST: &str = r"\\.\DISPLAY1";
pub(super) const SECOND: &str = r"\\.\DISPLAY2";
const THIRD: &str = r"\\.\DISPLAY3";

const BOUNDS: ScreenRectangle = ScreenRectangle {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1080,
};

/// A screen whose device interface path is its own name, so a renumbered
/// device name can be told from the screen it named before.
pub(super) fn screen(device_name: &str, is_primary: bool) -> KnownScreen {
    screen_with_path(device_name, is_primary, device_name)
}

fn screen_with_path(device_name: &str, is_primary: bool, path: &str) -> KnownScreen {
    KnownScreen {
        monitor: Monitor {
            device_name: device_name.to_owned(),
            bounds: BOUNDS,
            work_area: BOUNDS,
            is_primary,
            dpi: 96,
        },
        clues: clues(path),
        name: None,
        record: None,
    }
}

fn clues(path: &str) -> ConnectedScreen {
    ConnectedScreen {
        device_path: Some(format!("path of {path}")),
        ..ConnectedScreen::default()
    }
}

pub(super) fn config_with(sections: &[(&str, DockEdge, bool)]) -> ConfigFile {
    ConfigFile {
        screens: sections
            .iter()
            .map(|(device_name, edge, enabled)| {
                let mut section = ScreenSection::new((*device_name).to_owned());
                section.keys.edge = Some(*edge);
                section.keys.enabled = Some(*enabled);
                section
            })
            .collect(),
        ..ConfigFile::default()
    }
}

/// The bars the settings resolve to for `screens`, `main` being the screen
/// that was primary at startup.
pub(super) fn bars_for(
    screens: &[KnownScreen],
    config_file: &ConfigFile,
    main: Option<&str>,
) -> Vec<EffectiveBar> {
    let facts: Vec<ScreenFacts> = screens
        .iter()
        .map(|screen| ScreenFacts {
            device_name: &screen.monitor.device_name,
            is_main: main
                .is_some_and(|name| name.eq_ignore_ascii_case(&screen.monitor.device_name)),
            is_primary: screen.monitor.is_primary,
            bar: None,
        })
        .collect();
    resolve(&LookLayer::default(), config_file, &facts, crate::config::ThemeRules::UNCHECKED)
        .settings
        .bars
}

fn added(bars: &[EffectiveBar]) -> Vec<(usize, DockEdge)> {
    bars.iter().map(|bar| (bar.screen_index, bar.edge)).collect()
}

fn kept_on(fates: &[BarFate]) -> Vec<Option<(usize, DockEdge)>> {
    fates
        .iter()
        .map(|fate| match fate {
            BarFate::Keep { monitor_index, bar } => Some((*monitor_index, bar.edge)),
            BarFate::Remove => None,
        })
        .collect()
}

#[test]
fn startup_builds_the_main_bar_and_a_secondary_bar_on_every_other_screen() {
    let screens = [screen(FIRST, false), screen(SECOND, true)];
    let bars = bars_for(&screens, &ConfigFile::default(), Some(SECOND));
    let plan = plan_bars(&[], &screens, &bars);
    assert!(plan.existing.is_empty());
    assert_eq!(added(&plan.add), [(0, DockEdge::Bottom), (1, DockEdge::Bottom)]);
    assert!(!plan.add[0].is_main && plan.add[1].is_main);
}

#[test]
fn an_unchanged_topology_keeps_every_bar() {
    let screens = [screen(FIRST, true), screen(SECOND, false)];
    let config_file = config_with(&[(SECOND, DockEdge::Top, true)]);
    let bars = bars_for(&screens, &config_file, Some(FIRST));
    let existing = [bar_on(&screens[0]), bar_on(&screens[1])];
    let plan = plan_bars(&existing, &screens, &bars);
    assert_eq!(
        kept_on(&plan.existing),
        [Some((0, DockEdge::Bottom)), Some((1, DockEdge::Top))]
    );
    assert!(plan.add.is_empty());
}

pub(super) fn bar_on(screen: &KnownScreen) -> ExistingBar<'_> {
    ExistingBar {
        monitor_device_name: &screen.monitor.device_name,
        clues: &screen.clues,
        part: BarPart::Whole,
    }
}

#[test]
fn a_disconnected_monitor_loses_its_bar() {
    let before = [screen(FIRST, true), screen(SECOND, false)];
    let screens = [screen(FIRST, true)];
    let config_file = config_with(&[(SECOND, DockEdge::Top, true)]);
    let bars = bars_for(&screens, &config_file, Some(FIRST));
    let plan = plan_bars(&[bar_on(&before[0]), bar_on(&before[1])], &screens, &bars);
    assert_eq!(kept_on(&plan.existing), [Some((0, DockEdge::Bottom)), None]);
    assert!(plan.add.is_empty());
}

#[test]
fn a_connected_monitor_with_an_enabled_section_gains_a_bar_on_its_edge() {
    let screens = [screen(FIRST, true), screen(SECOND, false)];
    let config_file = config_with(&[(SECOND, DockEdge::Left, true)]);
    let bars = bars_for(&screens, &config_file, Some(FIRST));
    let plan = plan_bars(&[bar_on(&screens[0])], &screens, &bars);
    assert_eq!(kept_on(&plan.existing), [Some((0, DockEdge::Bottom))]);
    assert_eq!(added(&plan.add), [(1, DockEdge::Left)]);
}

#[test]
fn the_main_bar_stays_put_when_the_primary_changes() {
    let screens = [screen(FIRST, false), screen(SECOND, true)];
    let bars = bars_for(&screens, &ConfigFile::default(), Some(FIRST));
    let existing = [bar_on(&screens[0]), bar_on(&screens[1])];
    let plan = plan_bars(&existing, &screens, &bars);
    let main: Vec<bool> = plan
        .existing
        .iter()
        .map(|fate| matches!(fate, BarFate::Keep { bar, .. } if bar.is_main))
        .collect();
    assert_eq!(main, [true, false]);
}

#[test]
fn a_new_edge_keeps_the_bar_with_its_new_keys() {
    let screens = [screen(FIRST, true)];
    let config_file = config_with(&[(FIRST, DockEdge::Top, true)]);
    let bars = bars_for(&screens, &config_file, Some(FIRST));
    let plan = plan_bars(&[bar_on(&screens[0])], &screens, &bars);
    assert_eq!(kept_on(&plan.existing), [Some((0, DockEdge::Top))]);
    assert!(plan.add.is_empty());
}

#[test]
fn a_renumbered_monitor_is_followed_by_its_name_while_it_is_the_same_screen() {
    let screens = [screen(SECOND, true), screen(FIRST, false)];
    let config_file = config_with(&[(SECOND, DockEdge::Top, true)]);
    let bars = bars_for(&screens, &config_file, Some(SECOND));
    let plan = plan_bars(&[bar_on(&screens[0])], &screens, &bars);
    assert_eq!(kept_on(&plan.existing), [Some((0, DockEdge::Top))]);
}

#[test]
fn a_bar_whose_name_now_names_another_screen_is_rebuilt_never_moved() {
    let before = screen_with_path(FIRST, true, "dell");
    let swapped = [
        screen_with_path(FIRST, true, "lg"),
        screen_with_path(SECOND, false, "dell"),
    ];
    let bars = bars_for(&swapped, &ConfigFile::default(), Some(FIRST));
    let plan = plan_bars(&[bar_on(&before)], &swapped, &bars);
    assert_eq!(kept_on(&plan.existing), [None]);
    assert_eq!(added(&plan.add), [(0, DockEdge::Bottom), (1, DockEdge::Bottom)]);
}

#[test]
fn when_the_main_screen_goes_the_primary_keeps_a_bar() {
    let before = screen(FIRST, true);
    let screens = [screen(THIRD, true)];
    let bars = bars_for(&screens, &ConfigFile::default(), Some(FIRST));
    let plan = plan_bars(&[bar_on(&before)], &screens, &bars);
    assert_eq!(kept_on(&plan.existing), [None]);
    assert_eq!(added(&plan.add), [(0, DockEdge::Bottom)]);
    assert!(plan.add[0].is_main);
}

#[test]
fn a_bar_matches_its_monitor_ignoring_case() {
    let screens = [screen(FIRST, true), screen(SECOND, false)];
    let config_file = config_with(&[(SECOND, DockEdge::Top, true)]);
    let bars = bars_for(&screens, &config_file, None);
    let lower = ExistingBar {
        monitor_device_name: r"\\.\display2",
        clues: &screens[1].clues,
        part: BarPart::Whole,
    };
    let plan = plan_bars(&[lower], &screens, &bars);
    assert_eq!(kept_on(&plan.existing), [Some((1, DockEdge::Top))]);
}

#[test]
fn two_bars_for_one_monitor_keep_only_the_first() {
    let screens = [screen(FIRST, true)];
    let bars = bars_for(&screens, &ConfigFile::default(), Some(FIRST));
    let plan = plan_bars(&[bar_on(&screens[0]), bar_on(&screens[0])], &screens, &bars);
    assert_eq!(kept_on(&plan.existing), [Some((0, DockEdge::Bottom)), None]);
    assert!(plan.add.is_empty());
}
