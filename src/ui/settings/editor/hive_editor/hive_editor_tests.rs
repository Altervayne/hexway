//! The hive editor's view: the list opens and closes a hive, the open
//! hive's rows follow the list, and each control asks for its change.

use super::{HiveAction, HiveLine, HiveZone, MemberLine, hive_rows};
use crate::config::{BarStyle, HiveMode};
use crate::locale::Catalog;
use crate::ui::settings::SettingsView;
use crate::ui::settings::model::SettingsModel;
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model;
use std::time::Instant;

fn with_hive() -> SettingsModel {
    let mut settings = model();
    settings.hives = vec![HiveLine {
        id: "writing".to_owned(),
        name: "Writing".to_owned(),
        colour: Some("teal".to_owned()),
        mode: None,
        members: vec![
            MemberLine {
                id: "notes".to_owned(),
                title: "Notes".to_owned(),
                open: true,
                lead: true,
            },
            MemberLine {
                id: "chat".to_owned(),
                title: "Chat".to_owned(),
                open: false,
                lead: false,
            },
        ],
        zones: vec![HiveZone {
            member: 0,
            screen: r"\\.\DISPLAY1".to_owned(),
            rect: [0.0, 0.0, 0.5, 1.0],
        }],
    }];
    settings
}

fn act(view: &mut SettingsView, target: Target) -> SettingsAction {
    view.activate(target, Instant::now()).action
}

#[test]
fn the_list_opens_a_hive_and_its_rows_follow() {
    let empty = model();
    assert_eq!(hive_rows(&empty)[0].id, RowId::NoHives);
    let mut view = SettingsView::new(with_hive(), BarStyle::Premium, Catalog::english());
    assert_eq!(hive_rows(&view.model).len(), 1);
    act(&mut view, Target::Button(RowId::HiveItem(0)));
    let rows: Vec<RowId> = hive_rows(&view.model).iter().map(|spec| spec.id).collect();
    assert!(rows.contains(&RowId::HiveName));
    assert!(rows.contains(&RowId::HiveMember(1)));
    assert!(rows.contains(&RowId::HiveArrangement));
    act(&mut view, Target::Button(RowId::HiveItem(0)));
    assert_eq!(hive_rows(&view.model).len(), 1);
}

#[test]
fn each_control_asks_for_its_change_of_the_open_hive() {
    let mut view = SettingsView::new(with_hive(), BarStyle::Premium, Catalog::english());
    view.open_hive("writing");
    assert_eq!(view.page, Page::Hives);
    let id = || "writing".to_owned();
    assert_eq!(
        act(&mut view, Target::Segment(RowId::HiveOwnMode, 2)),
        SettingsAction::Hive(HiveAction::Mode {
            id: id(),
            mode: Some(HiveMode::OnTop)
        })
    );
    assert_eq!(act(&mut view, Target::Segment(RowId::HiveOwnMode, 0)), SettingsAction::None);
    assert_eq!(
        act(&mut view, Target::Line(RowId::HiveMember(1), 0)),
        SettingsAction::Hive(HiveAction::Lead {
            id: id(),
            member: "chat".to_owned()
        })
    );
    assert_eq!(
        act(&mut view, Target::Line(RowId::HiveMember(1), 1)),
        SettingsAction::Hive(HiveAction::Remove {
            id: id(),
            member: "chat".to_owned()
        })
    );
    assert_eq!(
        act(&mut view, Target::Line(RowId::HiveColour, 0)),
        SettingsAction::Hive(HiveAction::Colour {
            id: id(),
            colour: "slate".to_owned()
        })
    );
    assert_eq!(
        act(&mut view, Target::Button(RowId::HiveDelete)),
        SettingsAction::Hive(HiveAction::Delete(id()))
    );
    let renamed = view.apply_hive_field(RowId::HiveName, " Desk ").flatten();
    assert_eq!(
        renamed.map(|outcome| outcome.action),
        Some(SettingsAction::Hive(HiveAction::Rename {
            id: id(),
            name: "Desk".to_owned()
        }))
    );
    assert_eq!(view.apply_hive_field(RowId::HiveName, "Writing"), Some(None));
}
