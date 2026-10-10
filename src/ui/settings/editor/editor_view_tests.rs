//! The editors as the window drives them: what each input hands back, which
//! rows an open record shows, and what survives a fresh model.

use super::model::{ActionChoice, DraftKind, EditorItem, EditorModel};
use super::rows::{EditorRow, Field, editor_rows};
use crate::config::{BarStyle, RecordEdit, editor_records, store_from_text};
use crate::locale::Catalog;
use crate::ui::copy::builtin_name;
use crate::ui::settings::SettingsView;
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
        }],
        ..EditorModel::default()
    }
}

fn view() -> SettingsView {
    let mut settings = model_on_screens(&Default::default(), 2);
    settings.editor = editor_model();
    SettingsView::new(settings, BarStyle::Premium, Catalog::english())
}

fn record_of(action: SettingsAction) -> RecordEdit {
    match action {
        SettingsAction::Record { edit, .. } => edit,
        other => panic!("a record edit, not {other:?}"),
    }
}

#[test]
fn an_open_routine_shows_its_steps_and_the_expanded_one_its_fields_and_stage() {
    let mut view = view();
    view.open_record("routine.r1");
    let ids: Vec<RowId> = editor_rows(&view.model.editor)
        .iter()
        .map(|spec| spec.id)
        .collect();
    assert!(ids.contains(&RowId::Editor(EditorRow::Step(1))));
    assert!(ids.contains(&RowId::Editor(EditorRow::AddStep)));
    assert!(!ids.contains(&RowId::Editor(EditorRow::Stage)));
    view.activate(
        Target::StepAction(0, super::StepAction::Expand),
        Instant::now(),
    );
    let ids: Vec<RowId> = editor_rows(&view.model.editor)
        .iter()
        .map(|spec| spec.id)
        .collect();
    for field in [Field::Target, Field::Place, Field::IfOpen, Field::OnFailure] {
        assert!(
            ids.contains(&RowId::Editor(EditorRow::StepField(0, field))),
            "{field:?}"
        );
    }
    assert!(ids.contains(&RowId::Editor(EditorRow::Stage)));
}

#[test]
fn new_routine_makes_one_at_once_and_new_quick_command_only_starts_a_draft() {
    let mut view = view();
    let outcome = view.activate(Target::Button(RowId::NewRoutine), Instant::now());
    assert_eq!(
        record_of(outcome.action),
        RecordEdit::NewRoutine {
            name: "New routine".to_owned()
        }
    );
    let outcome = view.activate(Target::Button(RowId::NewCommand), Instant::now());
    assert_eq!(outcome.action, SettingsAction::None);
    assert_eq!(view.model.editor.view.draft, Some(DraftKind::Command(0)));
}

#[test]
fn a_typed_step_is_written_whole_after_the_expanded_step() {
    let mut view = view();
    view.open_record("routine.r1");
    let now = Instant::now();
    view.activate(Target::StepAction(0, super::StepAction::Expand), now);
    view.activate(Target::KindChip(0), now);
    assert_eq!(view.model.editor.view.draft, Some(DraftKind::OpenPath));
    let outcome = view
        .apply_editor_field(RowId::Editor(EditorRow::Draft), " https://example.com ")
        .expect("a change");
    assert_eq!(
        record_of(outcome.action),
        RecordEdit::AddStep {
            routine: "routine.r1".to_owned(),
            after: Some("routine_step.r1.s1".to_owned()),
            keys: vec![
                ("kind".to_owned(), "open".to_owned()),
                ("target".to_owned(), "url:https://example.com".to_owned()),
            ],
        }
    );
    assert_eq!(view.model.editor.view.draft, None);
}

#[test]
fn an_empty_draft_writes_nothing() {
    let mut view = view();
    view.open_record("routine.r1");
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
    let mut view = SettingsView::new(settings, BarStyle::Premium, Catalog::english());
    view.open_record("routine.r1");
    let now = Instant::now();
    view.activate(Target::StepAction(0, super::StepAction::Expand), now);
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
    let mut view = view();
    view.open_record("routine.r1");
    let outcome = view.activate(
        Target::StepAction(1, super::StepAction::Remove),
        Instant::now(),
    );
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
    let mut view = view();
    view.open_record("command.c1");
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
    }];
    let mut view = SettingsView::new(settings, BarStyle::Premium, Catalog::english());
    view.open_record("routine.r1");
    let now = Instant::now();
    view.activate(Target::StepAction(0, super::StepAction::Expand), now);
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
fn the_open_record_survives_a_fresh_model_and_goes_with_its_record() {
    let mut view = view();
    view.open_record("routine.r1");
    let mut fresh = model();
    fresh.editor = editor_model();
    view.set_model(fresh);
    assert_eq!(
        view.model.editor.view.selected.as_deref(),
        Some("routine.r1")
    );
    let mut gone = model();
    gone.editor = editor_model();
    gone.editor.routines.clear();
    gone.editor.records.routines.clear();
    view.set_model(gone);
    assert_eq!(view.model.editor.view.selected, None);
}

#[test]
fn open_even_if_already_open_shows_its_default_and_writes_a_choice() {
    let mut view = view();
    view.open_record("routine.r1");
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
