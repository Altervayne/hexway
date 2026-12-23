//! The tests of `plan_bars` for a screen with two bars, a dock and a top bar:
//! they are built, stay and go by part, against bars resolved the way the app
//! resolves them.

// -- Crate Imports --
use crate::app::state::bar_plan::{BarFate, ExistingBar, plan_bars};
use crate::app::state::bar_plan_tests::{FIRST, SECOND, bar_on, bars_for, config_with, screen};
use crate::app::state::screens::KnownScreen;
use crate::config::{BarForm, BarPart, ConfigFile, EffectiveBar, ScreenSection};

fn dock_on(names: &[&str]) -> ConfigFile {
    let mut config_file = config_with(&[]);
    for name in names {
        let mut section = ScreenSection::new((*name).to_owned());
        section.keys.form = Some(BarForm::Dock);
        config_file.screens.push(section);
    }
    config_file
}

fn part_on(screen: &KnownScreen, part: BarPart) -> ExistingBar<'_> {
    ExistingBar { part, ..bar_on(screen) }
}

/// The screen and part of every bar kept, `None` for one that goes.
fn parts_kept(fates: &[BarFate]) -> Vec<Option<(usize, BarPart)>> {
    fates
        .iter()
        .map(|fate| match fate {
            BarFate::Keep { monitor_index, bar } => Some((*monitor_index, bar.part)),
            BarFate::Remove => None,
        })
        .collect()
}

fn parts_added(bars: &[EffectiveBar]) -> Vec<(usize, BarPart)> {
    bars.iter().map(|bar| (bar.screen_index, bar.part)).collect()
}

const DOCK: BarPart = BarPart::Dock;
const TOP_BAR: BarPart = BarPart::TopBar;

#[test]
fn a_screen_in_dock_form_builds_two_bars_and_keeps_both_in_any_order() {
    let screens = [screen(FIRST, true)];
    let bars = bars_for(&screens, &dock_on(&[FIRST]), Some(FIRST));
    assert_eq!(parts_added(&plan_bars(&[], &screens, &bars).add), [(0, DOCK), (0, TOP_BAR)]);
    for order in [[DOCK, TOP_BAR], [TOP_BAR, DOCK]] {
        let existing = order.map(|part| part_on(&screens[0], part));
        let plan = plan_bars(&existing, &screens, &bars);
        assert_eq!(parts_kept(&plan.existing), order.map(|part| Some((0, part))));
        assert!(plan.add.is_empty());
    }
}

#[test]
fn a_part_that_is_missing_is_built_beside_the_one_that_stays() {
    let screens = [screen(FIRST, true)];
    let bars = bars_for(&screens, &dock_on(&[FIRST]), Some(FIRST));
    let plan = plan_bars(&[part_on(&screens[0], TOP_BAR)], &screens, &bars);
    assert_eq!(parts_kept(&plan.existing), [Some((0, TOP_BAR))]);
    assert_eq!(parts_added(&plan.add), [(0, DOCK)]);
}

#[test]
fn both_bars_of_a_lost_monitor_go_together() {
    let before = [screen(FIRST, true), screen(SECOND, false)];
    let screens = [screen(FIRST, true)];
    let bars = bars_for(&screens, &dock_on(&[SECOND]), Some(FIRST));
    let existing = [
        part_on(&before[1], DOCK),
        part_on(&before[0], BarPart::Whole),
        part_on(&before[1], TOP_BAR),
    ];
    let plan = plan_bars(&existing, &screens, &bars);
    assert_eq!(parts_kept(&plan.existing), [None, Some((0, BarPart::Whole)), None]);
    assert!(plan.add.is_empty());
}

#[test]
fn a_form_change_replaces_the_screen_s_bars_both_ways() {
    let screens = [screen(FIRST, true)];
    let docked = bars_for(&screens, &ConfigFile::default(), Some(FIRST));
    let dock = bars_for(&screens, &dock_on(&[FIRST]), Some(FIRST));
    let on = plan_bars(&[bar_on(&screens[0])], &screens, &dock);
    assert_eq!(parts_kept(&on.existing), [None]);
    assert_eq!(parts_added(&on.add), [(0, DOCK), (0, TOP_BAR)]);
    let off = plan_bars(&[part_on(&screens[0], DOCK), part_on(&screens[0], TOP_BAR)], &screens, &docked);
    assert_eq!(parts_kept(&off.existing), [None, None]);
    assert_eq!(parts_added(&off.add), [(0, BarPart::Whole)]);
}

#[test]
fn a_second_bar_for_one_part_is_removed() {
    let screens = [screen(FIRST, true)];
    let bars = bars_for(&screens, &dock_on(&[FIRST]), Some(FIRST));
    let existing = [DOCK, TOP_BAR, DOCK].map(|part| part_on(&screens[0], part));
    let plan = plan_bars(&existing, &screens, &bars);
    assert_eq!(parts_kept(&plan.existing), [Some((0, DOCK)), Some((0, TOP_BAR)), None]);
    assert!(plan.add.is_empty());
}

#[test]
fn a_dock_on_one_screen_leaves_the_docked_bar_of_the_other() {
    let screens = [screen(FIRST, true), screen(SECOND, false)];
    let bars = bars_for(&screens, &dock_on(&[SECOND]), Some(FIRST));
    let plan = plan_bars(&[bar_on(&screens[0]), bar_on(&screens[1])], &screens, &bars);
    assert_eq!(parts_kept(&plan.existing), [Some((0, BarPart::Whole)), None]);
    assert_eq!(parts_added(&plan.add), [(1, DOCK), (1, TOP_BAR)]);
}
