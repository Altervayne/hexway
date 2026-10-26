//! The hive editor: the Hives page lists a door to each hive, the editor
//! window shows the one it holds, and each control asks for its change.

use super::{HiveAction, HiveLine, HiveZone, MemberLine, hive_rows, record_rows};
use crate::config::{BarStyle, HiveMode};
use crate::locale::Catalog;
use crate::ui::settings::SettingsView;
use crate::ui::settings::editor::{RecordOpen, RecordRequest};
use crate::ui::settings::model::SettingsModel;
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model;
use std::time::{Duration, Instant};

fn with_hive() -> SettingsModel {
    let mut settings = model();
    let member = |id: &str, title: &str, lead: bool, window: Option<isize>| MemberLine {
        id: id.to_owned(),
        title: title.to_owned(),
        label: "Terminal 2".to_owned(),
        open: window.is_some(),
        lead,
        window,
        ..MemberLine::default()
    };
    settings.hives = vec![HiveLine {
        id: "writing".to_owned(),
        name: "Writing".to_owned(),
        colour: Some("teal".to_owned()),
        monogram: "W".to_owned(),
        glyph: None,
        mode: None,
        members: vec![member("notes", "Notes", true, Some(7)), member("chat", "Chat", false, None)],
        zones: vec![HiveZone {
            member: 0,
            screen: r"\\.\DISPLAY1".to_owned(),
            rect: [0.0, 0.0, 0.5, 1.0],
        }],
        arranged_elsewhere: false,
        rebuild: None,
    }];
    settings
}

fn hive_window(settings: SettingsModel) -> SettingsView {
    let request = RecordRequest::of(RecordOpen::Hive("writing".to_owned()));
    SettingsView::record_window(settings, BarStyle::Premium, Catalog::english(), (request, false))
}

fn act(view: &mut SettingsView, target: Target) -> SettingsAction {
    view.activate(target, Instant::now()).action
}

fn ids(view: &SettingsView) -> Vec<RowId> {
    record_rows(&view.model).iter().map(|spec| spec.id).collect()
}

#[test]
fn the_hives_page_lists_a_door_that_opens_the_hive_in_its_window() {
    assert_eq!(hive_rows(&model())[0].id, RowId::NoHives);
    let mut view = SettingsView::new(with_hive(), BarStyle::Premium, Catalog::english());
    assert_eq!(hive_rows(&view.model).len(), 1);
    let SettingsAction::OpenRecord(request) = act(&mut view, Target::Button(RowId::HiveItem(0))) else {
        panic!("its editor window");
    };
    assert_eq!(request.open, RecordOpen::Hive("writing".to_owned()));
}

#[test]
fn the_window_shows_the_hive_it_holds_and_its_lists_open_in_place() {
    let mut view = hive_window(with_hive());
    let rows = ids(&view);
    for row in [RowId::HiveName, RowId::HiveIcon, RowId::HiveMember(1), RowId::HiveArrangement, RowId::HiveDelete] {
        assert!(rows.contains(&row), "{row:?}");
    }
    assert!(!rows.contains(&RowId::HiveWindows), "the window list waits for its button");
    act(&mut view, Target::Button(RowId::HiveAddWindow));
    assert!(ids(&view).contains(&RowId::HiveWindows));
    act(&mut view, Target::Button(RowId::HiveReopens));
    let rows = ids(&view);
    assert!(rows.contains(&RowId::HiveReopensList) && !rows.contains(&RowId::HiveWindows), "one list at a time");
    let mut gone = with_hive();
    gone.hives.clear();
    view.set_model(gone);
    assert_eq!(ids(&view), [RowId::HiveGone]);
}

#[test]
fn each_control_asks_for_its_change_of_the_hive_it_holds() {
    let mut view = hive_window(with_hive());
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
    assert_eq!(act(&mut view, Target::Button(RowId::HiveIcon)), SettingsAction::Hive(HiveAction::Icon(id())));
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

#[test]
fn rename_and_f2_open_a_member_s_name_field_and_enter_asks_for_its_name() {
    let mut settings = with_hive();
    settings.hives[0].members[1].name = Some("Talk".to_owned());
    let mut view = hive_window(settings);
    let rename = |member| Target::Line(RowId::HiveMember(member), super::hive_input::RENAME);
    act(&mut view, rename(1));
    assert_eq!(view.field.as_ref().map(|field| (field.row, field.edit.text().to_owned())), Some((Some(RowId::HiveMember(1)), "Talk".to_owned())));
    let help = super::row_words(&view.model, RowId::HiveMember(1), Catalog::english()).map(|(_, help)| help);
    assert_eq!(help.as_deref(), Some("Enter keeps the name; an empty one goes back to Terminal 2."));
    let typed = view.apply_hive_field(RowId::HiveMember(1), "  Deep  work ").flatten().map(|outcome| outcome.action);
    let wanted = HiveAction::RenameMember { id: "writing".to_owned(), member: "chat".to_owned(), name: "Deep  work".to_owned() };
    assert_eq!(typed, Some(SettingsAction::Hive(wanted)));
    assert_eq!(view.model.editor.view.renaming, None, "the field is closed");
    act(&mut view, rename(1));
    assert_eq!(view.apply_hive_field(RowId::HiveMember(1), "Talk"), Some(None), "the same name changes nothing");
    act(&mut view, rename(1));
    let cleared = view.apply_hive_field(RowId::HiveMember(1), "   ").flatten().map(|outcome| outcome.action);
    let wanted = HiveAction::RenameMember { id: "writing".to_owned(), member: "chat".to_owned(), name: String::new() };
    assert_eq!(cleared, Some(SettingsAction::Hive(wanted)), "spaces only takes the name away");
    act(&mut view, rename(0));
    assert_eq!(view.apply_hive_field(RowId::HiveMember(0), ""), Some(None), "an unnamed one left empty");
    view.field = None;
    view.focus = Some(Target::Line(RowId::HiveMember(0), 1));
    view.rename_focused_member();
    assert_eq!(view.field.as_ref().map(|field| field.row), Some(Some(RowId::HiveMember(0))), "F2 on its row");
}

#[test]
fn a_member_s_open_name_field_follows_it_when_the_members_reorder_and_closes_when_it_goes() {
    let mut view = hive_window(with_hive());
    act(&mut view, Target::Line(RowId::HiveMember(1), super::hive_input::RENAME));
    let mut reordered = with_hive();
    reordered.hives[0].members.reverse();
    view.set_model(reordered);
    assert_eq!(view.field.as_ref().map(|field| field.row), Some(Some(RowId::HiveMember(0))), "the field moved with chat");
    let typed = view.apply_hive_field(RowId::HiveMember(1), "Talk").flatten().map(|outcome| outcome.action);
    let wanted = HiveAction::RenameMember { id: "writing".to_owned(), member: "chat".to_owned(), name: "Talk".to_owned() };
    assert_eq!(typed, Some(SettingsAction::Hive(wanted)), "written to the member it was opened for, whatever row it was on");
    act(&mut view, Target::Line(RowId::HiveMember(0), super::hive_input::RENAME));
    let mut gone = with_hive();
    gone.hives[0].members.remove(1);
    view.set_model(gone);
    assert!(view.field.is_none(), "its member is gone: the field closes");
    assert_eq!(view.model.editor.view.renaming, None);
}

#[test]
fn a_closed_member_its_routine_cannot_reopen_says_so() {
    let mut settings = with_hive();
    settings.hives[0].members[1].no_step = true;
    let view = hive_window(settings);
    let help = |member| super::row_words(&view.model, RowId::HiveMember(member), Catalog::english()).map(|(_, help)| help);
    assert_eq!(help(1).as_deref(), Some("No step of its routine reopens it."));
    assert_eq!(help(0).as_deref(), Some("Comes to the front first."), "the lead says it leads");
}

#[test]
fn a_window_s_name_in_opens_the_editor_at_its_member_s_field() {
    let request = RecordRequest {
        rename_member: Some("chat".to_owned()),
        ..RecordRequest::of(RecordOpen::Hive("writing".to_owned()))
    };
    let view = SettingsView::record_window(with_hive(), BarStyle::Premium, Catalog::english(), (request, false));
    assert_eq!(view.field.as_ref().map(|field| field.row), Some(Some(RowId::HiveMember(1))));
}

#[test]
fn delete_hive_asks_first_and_only_an_armed_yes_deletes() {
    let mut view = hive_window(with_hive());
    assert_eq!(act(&mut view, Target::Button(RowId::HiveDelete)), SettingsAction::None, "it asks");
    assert!(view.confirm.is_some());
    assert_eq!(act(&mut view, Target::ConfirmYes(RowId::HiveDelete)), SettingsAction::None, "not armed yet");
    let later = Instant::now() + Duration::from_secs(2);
    let outcome = view.activate(Target::ConfirmYes(RowId::HiveDelete), later);
    assert_eq!(outcome.action, SettingsAction::Hive(HiveAction::Delete("writing".to_owned())));
}
