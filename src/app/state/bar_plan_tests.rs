//! The tests of `plan_bars`: which bars stay, go, and are built as monitors and
//! settings change, against bars resolved the way the app resolves them.

use super::bar_plan::{BarFate, ExistingBar, plan_bars};
use crate::config::{
    ConfigFile, DockEdge, EffectiveBar, LookLayer, ScreenFacts, ScreenSection, resolve,
};
use crate::platform::{Monitor, ScreenRectangle};

const FIRST: &str = r"\\.\DISPLAY1";
const SECOND: &str = r"\\.\DISPLAY2";
const THIRD: &str = r"\\.\DISPLAY3";

const BOUNDS: ScreenRectangle = ScreenRectangle {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1080,
};

fn monitor(device_name: &str, is_primary: bool) -> Monitor {
    Monitor {
        device_name: device_name.to_owned(),
        bounds: BOUNDS,
        work_area: BOUNDS,
        is_primary,
        dpi: 96,
    }
}

fn bar(monitor_device_name: &str) -> ExistingBar<'_> {
    ExistingBar {
        monitor_device_name,
    }
}

fn config_with(sections: &[(&str, DockEdge, bool)]) -> ConfigFile {
    ConfigFile {
        screens: sections
            .iter()
            .map(|(device_name, edge, enabled)| ScreenSection {
                edge: Some(*edge),
                enabled: Some(*enabled),
                ..ScreenSection::new((*device_name).to_owned())
            })
            .collect(),
        ..ConfigFile::default()
    }
}

/// The bars the settings resolve to for `monitors`, `main` being the screen
/// that was primary at startup.
fn bars_for(
    monitors: &[Monitor],
    config_file: &ConfigFile,
    main: Option<&str>,
) -> Vec<EffectiveBar> {
    let screens: Vec<ScreenFacts> = monitors
        .iter()
        .map(|monitor| ScreenFacts {
            device_name: &monitor.device_name,
            is_main: main.is_some_and(|name| name.eq_ignore_ascii_case(&monitor.device_name)),
            is_primary: monitor.is_primary,
        })
        .collect();
    resolve(&LookLayer::default(), config_file, &screens, |_, _, _| Ok(()))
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
fn startup_builds_the_default_bar_on_the_main_screen_only() {
    let monitors = [monitor(FIRST, false), monitor(SECOND, true)];
    let bars = bars_for(&monitors, &ConfigFile::default(), Some(SECOND));
    let plan = plan_bars(&[], &monitors, &bars);
    assert!(plan.existing.is_empty());
    assert_eq!(added(&plan.add), [(1, DockEdge::Bottom)]);
}

#[test]
fn an_unchanged_topology_keeps_every_bar() {
    let monitors = [monitor(FIRST, true), monitor(SECOND, false)];
    let config_file = config_with(&[(SECOND, DockEdge::Top, true)]);
    let bars = bars_for(&monitors, &config_file, Some(FIRST));
    let plan = plan_bars(&[bar(FIRST), bar(SECOND)], &monitors, &bars);
    assert_eq!(
        kept_on(&plan.existing),
        [Some((0, DockEdge::Bottom)), Some((1, DockEdge::Top))]
    );
    assert!(plan.add.is_empty());
}

#[test]
fn a_disconnected_monitor_loses_its_bar() {
    let monitors = [monitor(FIRST, true)];
    let config_file = config_with(&[(SECOND, DockEdge::Top, true)]);
    let bars = bars_for(&monitors, &config_file, Some(FIRST));
    let plan = plan_bars(&[bar(FIRST), bar(SECOND)], &monitors, &bars);
    assert_eq!(kept_on(&plan.existing), [Some((0, DockEdge::Bottom)), None]);
    assert!(plan.add.is_empty());
}

#[test]
fn a_connected_monitor_with_an_enabled_section_gains_a_bar() {
    let monitors = [monitor(FIRST, true), monitor(SECOND, false)];
    let config_file = config_with(&[(SECOND, DockEdge::Left, true)]);
    let bars = bars_for(&monitors, &config_file, Some(FIRST));
    let plan = plan_bars(&[bar(FIRST)], &monitors, &bars);
    assert_eq!(kept_on(&plan.existing), [Some((0, DockEdge::Bottom))]);
    assert_eq!(added(&plan.add), [(1, DockEdge::Left)]);
}

#[test]
fn a_connected_monitor_without_a_section_gains_no_bar() {
    let monitors = [monitor(FIRST, true), monitor(SECOND, false)];
    let bars = bars_for(&monitors, &ConfigFile::default(), Some(FIRST));
    let plan = plan_bars(&[bar(FIRST)], &monitors, &bars);
    assert_eq!(kept_on(&plan.existing), [Some((0, DockEdge::Bottom))]);
    assert!(plan.add.is_empty());
}

#[test]
fn the_default_bar_stays_put_when_the_primary_changes() {
    let monitors = [monitor(FIRST, false), monitor(SECOND, true)];
    let bars = bars_for(&monitors, &ConfigFile::default(), Some(FIRST));
    let plan = plan_bars(&[bar(FIRST)], &monitors, &bars);
    assert_eq!(kept_on(&plan.existing), [Some((0, DockEdge::Bottom))]);
    assert!(plan.add.is_empty());
}

#[test]
fn a_new_edge_keeps_the_bar_with_its_new_keys() {
    let monitors = [monitor(FIRST, true)];
    let config_file = config_with(&[(FIRST, DockEdge::Top, true)]);
    let bars = bars_for(&monitors, &config_file, Some(FIRST));
    let plan = plan_bars(&[bar(FIRST)], &monitors, &bars);
    assert_eq!(kept_on(&plan.existing), [Some((0, DockEdge::Top))]);
    assert!(plan.add.is_empty());
}

#[test]
fn a_renumbered_monitor_is_followed_by_its_name() {
    let monitors = [monitor(SECOND, true), monitor(FIRST, false)];
    let config_file = config_with(&[(SECOND, DockEdge::Top, true)]);
    let bars = bars_for(&monitors, &config_file, Some(SECOND));
    let plan = plan_bars(&[bar(SECOND)], &monitors, &bars);
    assert_eq!(kept_on(&plan.existing), [Some((0, DockEdge::Top))]);
    assert!(plan.add.is_empty());
}

#[test]
fn when_the_main_screen_goes_the_primary_keeps_a_bar() {
    let monitors = [monitor(THIRD, true)];
    let bars = bars_for(&monitors, &ConfigFile::default(), Some(FIRST));
    let plan = plan_bars(&[bar(FIRST)], &monitors, &bars);
    assert_eq!(kept_on(&plan.existing), [None]);
    assert_eq!(added(&plan.add), [(0, DockEdge::Bottom)]);
}

#[test]
fn a_bar_matches_its_monitor_ignoring_case() {
    let monitors = [monitor(FIRST, true), monitor(SECOND, false)];
    let config_file = config_with(&[(SECOND, DockEdge::Top, true)]);
    let bars = bars_for(&monitors, &config_file, None);
    let plan = plan_bars(&[bar(r"\\.\display2")], &monitors, &bars);
    assert_eq!(kept_on(&plan.existing), [Some((1, DockEdge::Top))]);
    assert!(plan.add.is_empty());
}

#[test]
fn the_main_screen_matches_ignoring_case() {
    let monitors = [monitor(FIRST, true)];
    let bars = bars_for(&monitors, &ConfigFile::default(), Some(r"\\.\display1"));
    let plan = plan_bars(&[bar(FIRST)], &monitors, &bars);
    assert_eq!(kept_on(&plan.existing), [Some((0, DockEdge::Bottom))]);
    assert!(plan.add.is_empty());
    assert_eq!(added(&plan_bars(&[], &monitors, &bars).add), [(0, DockEdge::Bottom)]);
}

#[test]
fn two_bars_for_one_monitor_keep_only_the_first() {
    let monitors = [monitor(FIRST, true)];
    let bars = bars_for(&monitors, &ConfigFile::default(), Some(FIRST));
    let plan = plan_bars(&[bar(FIRST), bar(FIRST)], &monitors, &bars);
    assert_eq!(kept_on(&plan.existing), [Some((0, DockEdge::Bottom)), None]);
    assert!(plan.add.is_empty());
}
