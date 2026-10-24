//! The editor window's records over their life: a new routine written only
//! by a real change, handed back unwritten by Undo and held again by Redo,
//! with no shortcut until then; the Quick command chip with no command to
//! run; records in use that cannot be deleted, as the engine refuses them; a
//! run's stations and pause on its rows; and a swap dropping a half-made
//! step.

use super::hive_editor::row_reason as hive_reason;
use super::model::{DraftKind, EditorRun};
use super::record_open::{RecordOpen, RecordRequest};
use super::record_tests::{COMMAND_CHIP, act, ids, record, settings, window, window_in};
use super::row_reason;
use super::rows::EditorRow;
use super::step_head::station_of;
use crate::locale::Catalog;
use crate::ui::StationState;
use crate::ui::settings::outcome::{RunAnswer, SettingsAction};
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings_copy as copy;

#[test]
fn a_new_routine_writes_nothing_until_a_name_or_a_first_step() {
    let request = RecordRequest {
        pin_page: Some(2),
        ..RecordRequest::of(RecordOpen::NewRoutine)
    };
    let mut view = window_in(settings(), request.clone(), Catalog::english());
    assert!(view.field.is_some(), "the name opens selected");
    let rows = ids(&view);
    assert!(rows.contains(&RowId::Editor(EditorRow::AddStep)));
    assert!(!rows.contains(&RowId::Editor(EditorRow::Delete)), "nothing to delete");
    let name = RowId::Editor(EditorRow::Name);
    let unwritten = Catalog::english().text(copy::NEW_ROUTINE_NAME);
    assert!(view.apply_editor_field(name, unwritten).is_none(), "an untouched name writes nothing");
    view.edit_field(|edit| edit.insert(" Morning walk "));
    let named = view.leave_field().expect("a write");
    let written = SettingsAction::WriteRoutine {
        name: "Morning walk".to_owned(),
        first_step: None,
        pin_page: Some(2),
        to_side: false,
    };
    assert_eq!(named.action, written);
    let mut view = window_in(settings(), request, Catalog::english());
    act(&mut view, Target::KindChip(0));
    let first = view
        .apply_editor_field(RowId::Editor(EditorRow::Draft), "https://example.com")
        .expect("a write");
    let SettingsAction::WriteRoutine { name, first_step, .. } = first.action else {
        panic!("the routine written with its step");
    };
    assert_eq!(name, unwritten);
    let keys = first_step.expect("its first step");
    assert!(keys.contains(&("target".to_owned(), "url:https://example.com".to_owned())));
}

#[test]
fn a_routine_made_from_the_side_panels_add_is_written_for_the_panel() {
    let request = RecordRequest {
        to_side: true,
        ..RecordRequest::of(RecordOpen::NewRoutine)
    };
    let mut view = window_in(settings(), request, Catalog::english());
    view.edit_field(|edit| edit.insert("Walk"));
    let written = view.leave_field().map(|outcome| outcome.action);
    let expected = SettingsAction::WriteRoutine {
        name: "Walk".to_owned(),
        first_step: None,
        pin_page: None,
        to_side: true,
    };
    assert_eq!(written, Some(expected));
}

#[test]
fn undo_past_a_new_routines_writing_hands_back_the_unwritten_window_and_redo_holds_it_again() {
    let request = RecordRequest {
        pin_page: Some(1),
        ..RecordRequest::of(RecordOpen::NewRoutine)
    };
    let mut view = window_in(settings(), request, Catalog::english());
    let typed = |view: &mut crate::ui::settings::SettingsView| {
        view.edit_field(|edit| edit.insert("Walk"));
        view.leave_field().map(|outcome| outcome.action)
    };
    let written = SettingsAction::WriteRoutine {
        name: "Walk".to_owned(),
        first_step: None,
        pin_page: Some(1),
        to_side: false,
    };
    assert_eq!(typed(&mut view), Some(written.clone()));
    // The application writes it, as routine.r9, and the window holds it.
    let mut with_walk = settings();
    let walk = with_walk.editor.routines[1].clone();
    with_walk.editor.routines.push(crate::ui::settings::editor::EditorItem {
        section: "routine.r9".to_owned(),
        name: "Walk".to_owned(),
        ..walk
    });
    view.open_record("routine.r9");
    view.set_model(with_walk.clone());
    let held = RecordOpen::Record("routine.r9".to_owned());
    assert_eq!(view.record_open(), Some(&held));
    view.set_model(settings());
    assert_eq!(view.record_open(), Some(&RecordOpen::NewRoutine), "Undo: new again, not gone");
    assert!(!view.model.editor.view.gone);
    view.set_model(with_walk);
    assert_eq!(view.record_open(), Some(&held), "Redo: the window follows it back");
    view.set_model(settings());
    assert_eq!(typed(&mut view), Some(written), "written again, its tile still lands where asked");
}

#[test]
fn a_name_never_typed_writes_nothing_even_in_another_language() {
    let mut view = window(RecordOpen::NewRoutine);
    view.set_catalog(Catalog::bundled("fr").expect("bundled"));
    let left = view.leave_field().map(|outcome| outcome.action);
    assert!(left.as_ref().is_none_or(|action| *action == SettingsAction::None), "{left:?}");
}

#[test]
fn a_routine_not_written_yet_takes_no_shortcut_and_says_why() {
    let mut view = window(RecordOpen::NewRoutine);
    let hotkey = RowId::Editor(EditorRow::Hotkey);
    assert_eq!(row_reason(&view.model.editor, hotkey, Catalog::english()).as_deref(), Some("Name it first."));
    let french = Catalog::bundled("fr").expect("bundled");
    assert_eq!(row_reason(&view.model.editor, hotkey, french).as_deref(), Some("Nommez-la d'abord."));
    assert_eq!(act(&mut view, Target::HotkeyChange(hotkey)), SettingsAction::None);
    assert!(!view.capturing(), "nothing records a chord it would drop");
    let written = record("routine.r1");
    assert_eq!(row_reason(&written.model.editor, hotkey, Catalog::english()), None);
}

#[test]
fn a_quick_command_in_use_is_refused_by_the_editor_as_by_the_engine() {
    use crate::config::{IdSource, RecordEdit, RecordRefusal, editor_records, record_operations, store_from_text};
    struct Counting(u64);
    impl IdSource for Counting {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }
    // Any kind, any case: the engine refuses on the target alone.
    let file = "[routine.r1]\nname = Morning\n[routine_step.r1.s1]\norder = 1\nkind = Command\n\
                target = COMMAND.c1\n[command.c1]\nkind = run\nname = Build\nprogram = cargo.exe\n";
    let store = store_from_text(file);
    let edit = RecordEdit::DeleteCommand {
        command: "command.c1".to_owned(),
    };
    let refused = record_operations(&store, &edit, &mut Counting(0), &[]);
    assert!(matches!(refused, Err(RecordRefusal::InUse(_))), "{refused:?}");
    let mut settings = settings();
    settings.editor.records = editor_records(&store);
    let view = window_in(settings, RecordRequest::of(RecordOpen::Record("command.c1".to_owned())), Catalog::english());
    let delete = RowId::Editor(EditorRow::Delete);
    assert_eq!(
        row_reason(&view.model.editor, delete, Catalog::english()).as_deref(),
        Some("Not deleted: Morning still runs it.")
    );
}

#[test]
fn the_quick_command_chip_waits_while_no_command_can_run_and_lists_runnable_ones() {
    let mut view = record("routine.r1");
    let runnable: Vec<&str> = view.model.editor.runnable_commands().iter().map(|item| item.name.as_str()).collect();
    assert_eq!(runnable, ["Build"], "a search is left out");
    act(&mut view, Target::KindChip(COMMAND_CHIP));
    assert_eq!(view.model.editor.view.draft, Some(DraftKind::StepCommand));
    let mut settings = settings();
    settings.editor.commands.retain(|item| item.section == "command.c2");
    let request = RecordRequest::of(RecordOpen::Record("routine.r1".to_owned()));
    let mut none = window_in(settings, request, Catalog::english());
    assert!(none.model.editor.runnable_commands().is_empty());
    act(&mut none, Target::KindChip(COMMAND_CHIP));
    assert_eq!(none.model.editor.view.draft, None, "dimmed, it starts nothing");
}

#[test]
fn a_record_in_use_cannot_be_deleted_and_says_why() {
    let mut command = record("command.c1");
    let delete = RowId::Editor(EditorRow::Delete);
    let reason = row_reason(&command.model.editor, delete, Catalog::english());
    assert_eq!(reason.as_deref(), Some("Not deleted: Morning still runs it."));
    act(&mut command, Target::Button(delete));
    assert!(command.confirm.is_none(), "dimmed, it asks nothing");
    let mut hive = window(RecordOpen::Hive("writing".to_owned()));
    let reason = hive_reason(&hive.model, RowId::HiveDelete, Catalog::english());
    assert_eq!(reason.as_deref(), Some("Morning brings it forward."));
    act(&mut hive, Target::Button(RowId::HiveDelete));
    assert!(hive.confirm.is_none());
    let french = Catalog::bundled("fr").expect("bundled");
    let reason = hive_reason(&hive.model, RowId::HiveDelete, french);
    assert_eq!(reason.as_deref(), Some("La routine Morning l'active."));
}

#[test]
fn a_run_shows_its_stations_and_a_pause_answers_on_its_row() {
    let mut settings = settings();
    settings.editor.run = Some(EditorRun {
        routine: "routine.r1".to_owned(),
        stations: vec![StationState::Done, StationState::Failed, StationState::Pending],
        at: 1,
        paused: Some("The window did not open.".to_owned()),
        running: true,
    });
    let request = RecordRequest {
        step: Some(1),
        ..RecordRequest::of(RecordOpen::Record("routine.r1".to_owned()))
    };
    let mut view = window_in(settings.clone(), request, Catalog::english());
    assert_eq!(view.model.editor.view.expanded.as_deref(), Some("routine_step.r1.s2"), "opened on the failed step");
    assert_eq!(view.focus, Some(Target::StepRow(1)));
    let editor = &view.model.editor;
    assert_eq!(station_of(editor, 0), Some((StationState::Done, copy::STATION_DONE)));
    assert_eq!(station_of(editor, 1), Some((StationState::Failed, copy::STATION_PAUSED)));
    assert_eq!(station_of(editor, 2), Some((StationState::Pending, copy::STATION_WAITING)));
    let rows = ids(&view);
    assert!(rows.contains(&RowId::Editor(EditorRow::Running)));
    assert!(rows.contains(&RowId::Editor(EditorRow::Pause(1))));
    for (index, answer) in [RunAnswer::Retry, RunAnswer::Skip, RunAnswer::Stop].into_iter().enumerate() {
        let target = Target::Line(RowId::Editor(EditorRow::Pause(1)), index);
        assert_eq!(act(&mut view, target), SettingsAction::RunAnswer(answer));
    }
    let running = RowId::Editor(EditorRow::Running);
    assert_eq!(act(&mut view, Target::Button(running)), SettingsAction::RunAnswer(RunAnswer::Stop));
    let other = window_in(settings, RecordRequest::of(RecordOpen::Record("routine.r2".to_owned())), Catalog::english());
    assert_eq!(station_of(&other.model.editor, 0), None, "another routine's run is not this one's");
}

#[test]
fn swapping_records_drops_a_half_made_step() {
    let mut view = record("routine.r1");
    act(&mut view, Target::KindChip(2));
    assert!(view.model.editor.view.draft.is_some());
    view.show_record(RecordRequest::of(RecordOpen::Record("command.c1".to_owned())), false);
    assert_eq!(view.model.editor.view.draft, None);
    assert!(view.field.is_none());
    assert_eq!(view.model.editor.view.selected.as_deref(), Some("command.c1"));
    assert_eq!(view.window_title(), "Build - Quick command");
}
