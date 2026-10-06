//! The tests of `plan_bars`: which bars stay, go, and are built as monitors and
//! preferences change.

use super::bar_plan::{BarFate, ExistingBar, plan_bars};
use crate::config::{DockEdge, DockingConfiguration, MonitorDockingPreference};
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

/// A monitor. The plan reads no primary flag; it is set to show the scene.
fn monitor(device_name: &str, is_primary: bool) -> Monitor {
    Monitor {
        device_name: device_name.to_owned(),
        bounds: BOUNDS,
        work_area: BOUNDS,
        is_primary,
        dpi: 96,
    }
}

fn bar(monitor_device_name: &str, edge: DockEdge) -> ExistingBar<'_> {
    ExistingBar {
        monitor_device_name,
        edge,
    }
}

fn docking_with(preferences: &[(&str, DockEdge, bool)]) -> DockingConfiguration {
    let mut docking = DockingConfiguration::new();
    for (device_name, edge, enabled) in preferences {
        docking.set_preference(MonitorDockingPreference::new(
            (*device_name).to_owned(),
            *edge,
            *enabled,
        ));
    }
    docking
}

fn keep(monitor_index: usize) -> BarFate {
    BarFate::Keep { monitor_index }
}

#[test]
fn startup_builds_the_default_bar_on_the_primary_only() {
    let monitors = [monitor(FIRST, false), monitor(SECOND, true)];
    let plan = plan_bars(&[], &monitors, &DockingConfiguration::new(), Some(SECOND));
    assert!(plan.existing.is_empty());
    assert_eq!(plan.add, [(1, DockEdge::Bottom)]);
}

#[test]
fn an_unchanged_topology_keeps_every_bar() {
    let monitors = [monitor(FIRST, true), monitor(SECOND, false)];
    let docking = docking_with(&[(SECOND, DockEdge::Top, true)]);
    let existing = [bar(FIRST, DockEdge::Bottom), bar(SECOND, DockEdge::Top)];
    let plan = plan_bars(&existing, &monitors, &docking, Some(FIRST));
    assert_eq!(plan.existing, [keep(0), keep(1)]);
    assert!(plan.add.is_empty());
}

#[test]
fn a_disconnected_monitor_loses_its_bar() {
    let monitors = [monitor(FIRST, true)];
    let docking = docking_with(&[(SECOND, DockEdge::Top, true)]);
    let existing = [bar(FIRST, DockEdge::Bottom), bar(SECOND, DockEdge::Top)];
    let plan = plan_bars(&existing, &monitors, &docking, Some(FIRST));
    assert_eq!(plan.existing, [keep(0), BarFate::Remove]);
    assert!(plan.add.is_empty());
}

#[test]
fn a_connected_monitor_with_an_enabled_section_gains_a_bar() {
    let monitors = [monitor(FIRST, true), monitor(SECOND, false)];
    let docking = docking_with(&[(SECOND, DockEdge::Left, true)]);
    let existing = [bar(FIRST, DockEdge::Bottom)];
    let plan = plan_bars(&existing, &monitors, &docking, Some(FIRST));
    assert_eq!(plan.existing, [keep(0)]);
    assert_eq!(plan.add, [(1, DockEdge::Left)]);
}

#[test]
fn a_connected_monitor_without_a_section_gains_no_bar() {
    let monitors = [monitor(FIRST, true), monitor(SECOND, false)];
    let existing = [bar(FIRST, DockEdge::Bottom)];
    let plan = plan_bars(
        &existing,
        &monitors,
        &DockingConfiguration::new(),
        Some(FIRST),
    );
    assert_eq!(plan.existing, [keep(0)]);
    assert!(plan.add.is_empty());
}

#[test]
fn the_default_bar_stays_put_when_the_primary_changes() {
    let monitors = [monitor(FIRST, false), monitor(SECOND, true)];
    let existing = [bar(FIRST, DockEdge::Bottom)];
    let plan = plan_bars(
        &existing,
        &monitors,
        &DockingConfiguration::new(),
        Some(FIRST),
    );
    assert_eq!(plan.existing, [keep(0)]);
    assert!(plan.add.is_empty());
}

#[test]
fn a_new_edge_removes_the_bar_and_builds_it_again() {
    let monitors = [monitor(FIRST, true)];
    let docking = docking_with(&[(FIRST, DockEdge::Top, true)]);
    let existing = [bar(FIRST, DockEdge::Bottom)];
    let plan = plan_bars(&existing, &monitors, &docking, Some(FIRST));
    assert_eq!(plan.existing, [BarFate::Remove]);
    assert_eq!(plan.add, [(0, DockEdge::Top)]);
}

#[test]
fn a_renumbered_monitor_is_followed_by_its_name() {
    let monitors = [monitor(SECOND, true), monitor(FIRST, false)];
    let docking = docking_with(&[(SECOND, DockEdge::Top, true)]);
    let existing = [bar(SECOND, DockEdge::Top)];
    let plan = plan_bars(&existing, &monitors, &docking, Some(SECOND));
    assert_eq!(plan.existing, [keep(0)]);
    assert!(plan.add.is_empty());
}

#[test]
fn the_default_bar_does_not_move_to_a_new_primary_when_its_monitor_goes() {
    let monitors = [monitor(THIRD, true)];
    let existing = [bar(FIRST, DockEdge::Bottom)];
    let plan = plan_bars(
        &existing,
        &monitors,
        &DockingConfiguration::new(),
        Some(FIRST),
    );
    assert_eq!(plan.existing, [BarFate::Remove]);
    assert!(plan.add.is_empty());
}

#[test]
fn a_bar_matches_its_monitor_ignoring_case() {
    let monitors = [monitor(FIRST, true), monitor(SECOND, false)];
    let docking = docking_with(&[(SECOND, DockEdge::Top, true)]);
    let existing = [bar(r"\\.\display2", DockEdge::Top)];
    let plan = plan_bars(&existing, &monitors, &docking, None);
    assert_eq!(plan.existing, [keep(1)]);
    assert!(plan.add.is_empty());
}

#[test]
fn the_default_bar_monitor_matches_ignoring_case() {
    let monitors = [monitor(FIRST, true)];
    let existing = [bar(FIRST, DockEdge::Bottom)];
    let docking = DockingConfiguration::new();
    let plan = plan_bars(&existing, &monitors, &docking, Some(r"\\.\display1"));
    assert_eq!(plan.existing, [keep(0)]);
    assert!(plan.add.is_empty());
    let startup = plan_bars(&[], &monitors, &docking, Some(r"\\.\display1"));
    assert_eq!(startup.add, [(0, DockEdge::Bottom)]);
}

#[test]
fn two_bars_for_one_monitor_keep_only_the_first() {
    let monitors = [monitor(FIRST, true)];
    let existing = [bar(FIRST, DockEdge::Bottom), bar(FIRST, DockEdge::Bottom)];
    let plan = plan_bars(
        &existing,
        &monitors,
        &DockingConfiguration::new(),
        Some(FIRST),
    );
    assert_eq!(plan.existing, [keep(0), BarFate::Remove]);
    assert!(plan.add.is_empty());
}
