//! The editors as the editor window drives them: what each input hands
//! back, which rows an open record shows, and what survives a fresh model.

use super::model::{ActionChoice, DraftKind, EditorItem, EditorModel};
use super::record_open::{RecordOpen, RecordRequest};
use super::rows::{EditorRow, Field, list_rows};
use super::{StepAction, record_rows};
use crate::config::{BarStyle, RecordEdit, editor_records, store_from_text};
use crate::locale::Catalog;
use crate::ui::copy::builtin_name;
use crate::ui::settings::SettingsView;
use crate::ui::settings::model::SettingsModel;
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::{model, model_on_screens};
use std::time::Instant;

const FILE: &str = "\
[routine.r1]
name = Start work
[routine_step.r1.s1]
order = 1
kind = open
target = path:F:\\Dev\\hexway
[routine_step.r1.s2]
order = 2
kind = wait
milliseconds = 1000
[command.c1]
kind = run
name = Build
program = cargo.exe
argument.1 = build
";

fn editor_model() -> EditorModel {
    let store = store_from_text(FILE);
    let item = |section: &str, name: &str| EditorItem {
        section: section.to_owned(),
        name: name.to_owned(),
        line: String::new(),
        usable: true,
    };
    EditorModel {
        records: editor_records(&store),
        routines: vec![item("routine.r1", "Start work")],
        commands: vec![item("command.c1", "Build")],
        actions: vec![ActionChoice {
            token: "lock",
            name: builtin_name("lock").expect("a name"),
            not_added: None,
        }],
        ..EditorModel::default()
    }
}

/// The editor window over `settings`, holding `section`.
fn window_on(settings: SettingsModel, section: &str) -> SettingsView {
    let request = RecordRequest::of(RecordOpen::Record(section.to_owned()));
    SettingsView::record_window(settings, BarStyle::Premium, Catalog::english(), (request, false))
}

fn view(section: &str) -> SettingsView {
    let mut settings = model_on_screens(&Default::default(), 2);
    settings.editor = editor_model();
    window_on(settings, section)
}

fn ids(view: &SettingsView) -> Vec<RowId> {
    record_rows(&view.model.editor).iter().map(|spec| spec.id).collect()
}

fn record_of(action: SettingsAction) -> RecordEdit {
    match action {
        SettingsAction::Record { edit, .. } => edit,
        other => panic!("a record edit, not {other:?}"),
    }
}

#[test]
fn an_open_routine_shows_its_steps_and_the_one_open_its_fields_under_their_groups() {
    let mut view = view("routine.r1");
    let rows = ids(&view);
    assert!(rows.contains(&RowId::Editor(EditorRow::Step(1))));
    assert!(rows.contains(&RowId::Editor(EditorRow::AddStep)));
    assert!(!rows.contains(&RowId::Editor(EditorRow::Stage)), "no step places a window yet");
    view.activate(Target::StepRow(0), Instant::now());
    let rows = ids(&view);
    for field in [Field::Target, Field::Place, Field::IfOpen, Field::OnFailure] {
        assert!(rows.contains(&RowId::Editor(EditorRow::StepField(0, field))), "{field:?}");
    }
    let at = |id| rows.iter().position(|row| *row == RowId::Editor(id)).expect("a row");
    assert!(at(EditorRow::WhatItDoes(0)) < at(EditorRow::StepField(0, Field::Target)));
    assert!(at(EditorRow::ItsWindow(0)) < at(EditorRow::StepField(0, Field::WaitForWindow)));
    assert!(at(EditorRow::StepActions(0)) < at(EditorRow::Step(1)), "its actions close its well");
    view.activate(Target::StepRow(0), Instant::now());
    assert!(!ids(&view).contains(&RowId::Editor(EditorRow::StepField(0, Field::Target))), "a second click closes it");
}

#[test]
fn the_routines_page_lists_each_record_as_a_door_to_its_editor_window() {
    let mut settings = model();
    settings.editor = editor_model();
    let rows: Vec<RowId> = list_rows(&settings.editor).iter().map(|spec| spec.id).collect();
    assert_eq!(
        rows,
        [RowId::EditorItem(0), RowId::NewRoutine, RowId::EditorItem(1), RowId::NewCommand],
        "the routines, then the quick commands, each list with its own New"
    );
    let mut view = SettingsView::new(settings, BarStyle::Premium, Catalog::english());
    let now = Instant::now();
    let opened = |action| match action {
        SettingsAction::OpenRecord(request) => request.open,
        other => panic!("an editor window, not {other:?}"),
    };
    let door = view.activate(Target::Button(RowId::EditorItem(1)), now);
    assert_eq!(opened(door.action), RecordOpen::Record("command.c1".to_owned()));
    let routine = view.activate(Target::Button(RowId::NewRoutine), now);
    assert_eq!(opened(routine.action), RecordOpen::NewRoutine, "nothing is written yet");
    let command = view.activate(Target::Button(RowId::NewCommand), now);
    assert_eq!(opened(command.action), RecordOpen::NewCommand);
}

#[test]
fn the_bottom_add_a_step_appends_and_add_a_step_after_inserts_after_its_step() {
    let mut view = view("routine.r1");
    let now = Instant::now();
    view.activate(Target::StepRow(0), now);
    view.activate(Target::KindChip(0), now);
    assert_eq!(view.model.editor.view.draft, Some(DraftKind::OpenPath));
    let outcome = view
        .apply_editor_field(RowId::Editor(EditorRow::Draft), " https://example.com ")
        .expect("a change");
    let keys = vec![
        ("kind".to_owned(), "open".to_owned()),
        ("target".to_owned(), "url:https://example.com".to_owned()),
    ];
    let added = |after: Option<&str>| RecordEdit::AddStep {
        routine: "routine.r1".to_owned(),
        after: after.map(str::to_owned),
        keys: keys.clone(),
    };
    assert_eq!(record_of(outcome.action), added(None), "even with step 1 open");
    assert_eq!(view.model.editor.view.draft, None);
    view.activate(Target::StepAction(0, StepAction::AddAfter), now);
    assert!(ids(&view).contains(&RowId::Editor(EditorRow::AfterChips(0))));
    view.activate(Target::AfterChip(0), now);
    let outcome = view
        .apply_editor_field(RowId::Editor(EditorRow::Draft), " https://example.com ")
        .expect("a change");
    assert_eq!(record_of(outcome.action), added(Some("routine_step.r1.s1")));
}

#[test]
fn an_empty_draft_writes_nothing() {
    let mut view = view("routine.r1");
    view.activate(Target::KindChip(2), Instant::now());
    let outcome = view.apply_editor_field(RowId::Editor(EditorRow::Draft), "   ");
    assert!(outcome.is_none_or(|outcome| outcome.action == SettingsAction::None));
}

#[test]
fn a_zone_on_any_screen_but_the_main_one_names_that_screen_itself() {
    let mut settings = model_on_screens(&Default::default(), 3);
    for (index, line) in settings.screens.iter_mut().enumerate() {
        line.bar.is_main = index == 0;
    }
    settings.editor = editor_model();
    let mut view = window_on(settings, "routine.r1");
    let now = Instant::now();
    view.activate(Target::StepRow(0), now);
    for (screen, named) in [(0, None), (1, Some(1)), (2, Some(2))] {
        let outcome = view.activate(Target::Zone(screen, 0), now);
        let SettingsAction::PlaceStep {
            step, zone, screen, ..
        } = outcome.action
        else {
            panic!("a placement");
        };
        assert_eq!(step, "routine_step.r1.s1");
        assert_eq!(zone, "left_half");
        assert_eq!(screen, named, "the far screen is never the near one");
    }
}

#[test]
fn removing_a_step_is_announced_with_its_undo() {
    let mut view = view("routine.r1");
    let outcome = view.activate(Target::StepAction(1, StepAction::Remove), Instant::now());
    let SettingsAction::Record { edit, announce, .. } = outcome.action else {
        panic!("a record edit");
    };
    assert!(announce);
    assert_eq!(
        edit,
        RecordEdit::RemoveStep {
            routine: "routine.r1".to_owned(),
            step: "routine_step.r1.s2".to_owned(),
        }
    );
}

#[test]
fn a_kind_change_waits_for_its_first_field_then_swaps_the_keys() {
    let mut view = view("command.c1");
    let now = Instant::now();
    let outcome = view.activate(Target::Segment(RowId::Editor(EditorRow::Kind), 3), now);
    assert!(!matches!(outcome.action, SettingsAction::Record { .. }));
    let outcome = view
        .apply_editor_field(RowId::Editor(EditorRow::Draft), "release notes")
        .expect("a change");
    let RecordEdit::SetKeys { record, keys } = record_of(outcome.action) else {
        panic!("a key change");
    };
    assert_eq!(record, "command.c1");
    assert!(keys.contains(&("program".to_owned(), None)));
    assert!(keys.contains(&("argument.1".to_owned(), None)));
    assert!(keys.contains(&("kind".to_owned(), Some("search".to_owned()))));
    assert!(keys.contains(&("query".to_owned(), Some("release notes".to_owned()))));
    assert!(
        keys.iter().all(|(key, _)| key != "ask_first"),
        "a change of kind keeps Ask first"
    );
}

#[test]
fn a_captured_window_replaces_the_whole_matcher() {
    let mut settings = model_on_screens(&Default::default(), 2);
    settings.editor = editor_model();
    settings.editor.windows = vec![super::WindowChoice {
        title: "Inbox".to_owned(),
        app_name: "Mail".to_owned(),
        process: "olk.exe".to_owned(),
        app_user_model_id: Some("Microsoft.OutlookForWindows".to_owned()),
        explorer_folder: None,
        window: 7,
        process_id: 70,
    }];
    let mut view = window_on(settings, "routine.r1");
    let now = Instant::now();
    view.activate(Target::StepRow(0), now);
    let capture = RowId::Editor(EditorRow::StepField(0, Field::Capture));
    view.activate(Target::Button(capture), now);
    let windows = RowId::Editor(EditorRow::Windows(0));
    let outcome = view.activate(Target::Choice(windows, 0), now);
    let RecordEdit::SetKeys { keys, .. } = record_of(outcome.action) else {
        panic!("a key change");
    };
    let aumid = Some("Microsoft.OutlookForWindows".to_owned());
    assert!(keys.contains(&("match_aumid".to_owned(), aumid)));
    assert!(keys.contains(&("match_process".to_owned(), Some("olk.exe".to_owned()))));
    for stale in ["match_process_path", "match_class", "title", "title_rule"] {
        assert!(keys.contains(&(stale.to_owned(), None)), "{stale}");
    }
}

#[test]
fn the_record_survives_a_fresh_model_and_one_gone_leaves_its_line() {
    let mut view = view("routine.r1");
    let mut fresh = model();
    fresh.editor = editor_model();
    view.set_model(fresh);
    assert_eq!(view.model.editor.view.selected.as_deref(), Some("routine.r1"));
    assert!(!view.model.editor.view.gone);
    let mut gone = model();
    gone.editor = editor_model();
    gone.editor.routines.clear();
    gone.editor.records.routines.clear();
    view.set_model(gone);
    assert!(view.model.editor.view.gone);
    assert_eq!(ids(&view), [RowId::Editor(EditorRow::Gone)], "one line, and Close in the foot");
}

#[test]
fn open_even_if_already_open_shows_its_default_and_writes_a_choice() {
    let mut view = view("routine.r1");
    let row = RowId::Editor(EditorRow::StepField(0, Field::IfOpen));
    assert!(
        !view.toggled(row),
        "a step with no arguments uses the open window"
    );
    let outcome = view.activate(Target::Toggle(row), Instant::now());
    assert_eq!(
        record_of(outcome.action),
        RecordEdit::SetKeys {
            record: "routine_step.r1.s1".to_owned(),
            keys: vec![("if_open".to_owned(), Some("another".to_owned()))],
        }
    );
}
