//! The side panel in a setup file: its side and items set only when the file
//! has them and its pages replace the person's, never when it adds pages; an
//! old file's `band` brought as the panel reads it; each quick command or
//! routine an item names coming as the import mapped it, or left out and
//! counted; hostile lists held within an edit's limits; the retired `band`
//! taken out with the write; and an export carrying both keys with Start.

use super::import_side::planned_side_items;
use super::bundle_hostile_tests::{applied, import_with};
use super::{ImportMode, LeftOut};
use crate::config::look::{BandEntry, PanelSide, SideItem};
use crate::config::{SettingKey, store_from_text};

const HEAD: &str = "[export]\nschema = 1\nparts = look, bar, start, commands, keyboard\n";

fn unresolved(plan: &super::ImportPlan) -> usize {
    plan.left_out
        .iter()
        .map(|left| match left {
            LeftOut::Unresolved(count) => *count,
            _ => 0,
        })
        .sum()
}

#[test]
fn a_file_without_the_panel_keeps_the_persons_and_one_with_it_sets_it() {
    let store = store_from_text("[start]\nside = left\nside_items = builtin:lock, divider\n");
    for mode in [ImportMode::AddPages, ImportMode::ReplacePages] {
        let none = import_with(&store, &format!("{HEAD}[page.q]\norder = 1\n"), &[], mode);
        let after = applied(&store, &none);
        assert_eq!(after.setting_text(SettingKey::StartSideItems).as_deref(), Some("builtin:lock, divider"));
        assert_eq!(after.look().start_side, Some(PanelSide::Left));
    }
    let set = import_with(&store, &format!("{HEAD}[start]\nside = RIGHT\nside_items = Divider\n"), &[], ImportMode::ReplacePages);
    let after = applied(&store, &set);
    assert_eq!(after.look().start_side_items, Some(vec![SideItem::Divider]));
    assert_eq!(after.look().start_side, Some(PanelSide::Right));
}

#[test]
fn adding_pages_never_replaces_the_persons_panel() {
    let store = store_from_text("[start]\nside = left\nside_items = builtin:lock, divider\n");
    let text = format!("{HEAD}[start]\nside = right\nside_items = divider\nband = builtin:snip\n[page.q]\norder = 1\n");
    let plan = import_with(&store, &text, &[], ImportMode::AddPages);
    assert_eq!(planned_side_items(&plan), None);
    let after = applied(&store, &plan);
    assert_eq!(after.setting_text(SettingKey::StartSideItems).as_deref(), Some("builtin:lock, divider"));
    assert_eq!(after.look().start_side, Some(PanelSide::Left));
}

#[test]
fn an_old_files_band_comes_as_the_first_icon_row_with_its_commands_mapped_and_the_rest_counted() {
    let store = store_from_text("[start]\nband = builtin:snip\n");
    let text = format!(
        "{HEAD}[command.c1]\nkind = search\nname = Find\nquery = x\n[start]\nband = builtin:lock, command.c1, command.missing\n"
    );
    let plan = import_with(&store, &text, &[], ImportMode::ReplacePages);
    assert_eq!(unresolved(&plan), 1, "the command the file does not hold is counted");
    let after = applied(&store, &plan);
    let items = after.look().start_side_items.clone().expect("set");
    let SideItem::Icons(row) = &items[0] else {
        panic!("{items:?}");
    };
    assert_eq!(row[0], BandEntry::Builtin("lock".to_owned()));
    assert!(matches!(&row[1], BandEntry::Command(id) if id != "c1"), "mapped: {row:?}");
    assert_eq!(row.len(), 2);
    assert!(!after.line_texts().iter().any(|line| line.starts_with("band")), "the band goes with the write");
}

#[test]
fn hostile_lists_are_planned_within_an_edits_limits_and_never_copied_raw() {
    let store = store_from_text("");
    let many = vec!["divider"; 10_000].join(", ");
    let row = (0..9).map(|_| "builtin:lock").collect::<Vec<_>>().join(" ");
    let text = format!("{HEAD}[start]\nside_items = icons: {row}, \u{7}bell, icons:, {many}\n");
    let plan = import_with(&store, &text, &[], ImportMode::ReplacePages);
    let value = planned_side_items(&plan).expect("planned");
    assert!(!value.chars().any(char::is_control), "{value:?}");
    let items = SideItem::parse_list(&value);
    assert_eq!(items.len(), 31, "thirty-two planned, the bell's left off the write");
    assert_eq!(items[0].entries().len(), crate::config::look::ICON_ROW_CAP);
    assert_eq!(items[1], SideItem::Icons(Vec::new()));
}

#[test]
fn an_export_carries_the_side_and_the_items_with_start() {
    let store = store_from_text("[start]\nside = left\nside_items = icons: builtin:lock, builtin:downloads\n");
    let plan = super::export_bundle(&store, &super::BundlePart::DEFAULT, &[], None, "2026-10-23");
    for line in ["side = left", "side_items = icons: builtin:lock, builtin:downloads"] {
        assert!(plan.text.contains(line), "{line} in {}", plan.text);
    }
}
