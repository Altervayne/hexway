//! The editor window as a person meets it: its caption, the header's Test
//! run and why it waits, one step open at a time, a step row's keys, Esc
//! cancelling only the innermost thing, and Delete asking first. The model
//! and window these tests, `record_keys_tests` and `record_life_tests` share
//! live here.

use super::hive_editor::HiveLine;
use super::model::{DraftKind, EditorItem, EditorModel, EditorRun};
use super::record_open::{RecordOpen, RecordRequest};
use super::record_rows;
use super::rows::EditorRow;
use crate::config::{BarStyle, RecordEdit, editor_records, store_from_text};
use crate::locale::Catalog;
use crate::ui::StationState;
use crate::ui::settings::SettingsView;
use crate::ui::settings::model::SettingsModel;
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model_on_screens;
use crate::ui::settings_copy as copy;
use std::time::{Duration, Instant};

const FILE: &str = "\
[routine.r1]
name = Morning
[routine_step.r1.s1]
order = 1
kind = open
target = path:F:\\Dev\\hexway
[routine_step.r1.s2]
order = 2
kind = hive
target = hive.writing
[routine_step.r1.s3]
order = 3
kind = command
target = command.c1
[routine.r2]
name = Evening
[command.c1]
kind = run
name = Build
program = cargo.exe
argument.1 = build
[command.c2]
kind = search
name = Docs
query = release notes
";

/// The Quick command chip, fourth of the kinds "Add a step" offers.
pub(super) const COMMAND_CHIP: usize = 3;

fn editor_model() -> EditorModel {
    let item = |section: &str, name: &str, line: &str| EditorItem {
        section: section.to_owned(),
        name: name.to_owned(),
        line: line.to_owned(),
        usable: true,
    };
    EditorModel {
        records: editor_records(&store_from_text(FILE)),
        routines: vec![item("routine.r1", "Morning", ""), item("routine.r2", "Evening", "")],
        commands: vec![item("command.c1", "Build", "cargo.exe build"), item("command.c2", "Docs", "")],
        ..EditorModel::default()
    }
}

/// Morning, which brings Writing forward and runs Build; Evening, with no
/// step; Build, and Docs, a search; and the hive Writing.
pub(super) fn settings() -> SettingsModel {
    let mut settings = model_on_screens(&Default::default(), 2);
    settings.editor = editor_model();
    settings.hives = vec![HiveLine {
        id: "writing".to_owned(),
        name: "Writing".to_owned(),
        colour: None,
        monogram: "W".to_owned(),
        glyph: None,
        mode: None,
        members: Vec::new(),
        zones: Vec::new(),
        arranged_elsewhere: false,
        rebuild: None,
    }];
    settings
}

pub(super) fn window_in(settings: SettingsModel, request: RecordRequest, catalog: &'static Catalog) -> SettingsView {
    SettingsView::record_window(settings, BarStyle::Premium, catalog, (request, false))
}

pub(super) fn window(open: RecordOpen) -> SettingsView {
    window_in(settings(), RecordRequest::of(open), Catalog::english())
}

pub(super) fn record(section: &str) -> SettingsView {
    window(RecordOpen::Record(section.to_owned()))
}

pub(super) fn ids(view: &SettingsView) -> Vec<RowId> {
    record_rows(&view.model.editor).iter().map(|spec| spec.id).collect()
}

pub(super) fn act(view: &mut SettingsView, target: Target) -> SettingsAction {
    view.activate(target, Instant::now()).action
}

fn edit_of(action: SettingsAction) -> RecordEdit {
    match action {
        SettingsAction::Record { edit, .. } => edit,
        other => panic!("a record edit, not {other:?}"),
    }
}

#[test]
fn the_caption_names_the_record_and_its_kind() {
    assert_eq!(record("routine.r1").window_title(), "Morning - Routine");
    assert_eq!(record("command.c1").window_title(), "Build - Quick command");
    assert_eq!(window(RecordOpen::Hive("writing".to_owned())).window_title(), "Writing - Hive");
    let unwritten = Catalog::english().text(copy::NEW_ROUTINE_NAME);
    assert_eq!(window(RecordOpen::NewRoutine).window_title(), format!("{unwritten} - Routine"));
    let french = Catalog::bundled("fr").expect("bundled");
    let request = RecordRequest::of(RecordOpen::Record("command.c1".to_owned()));
    assert_eq!(window_in(settings(), request, french).window_title(), "Build - Commande rapide");
}

#[test]
fn the_header_tries_the_record_and_test_run_waits_with_its_reason() {
    let mut view = record("routine.r1");
    assert_eq!(view.header_reason(), None);
    assert_eq!(act(&mut view, Target::HeaderAction), SettingsAction::TestRecord("routine.r1".to_owned()));
    let mut empty = record("routine.r2");
    assert_eq!(empty.header_reason(), Some(copy::ADD_STEP_FIRST));
    assert_eq!(act(&mut empty, Target::HeaderAction), SettingsAction::None, "dimmed, it does nothing");
    let mut settings = settings();
    settings.editor.run = Some(EditorRun {
        routine: "routine.r1".to_owned(),
        stations: vec![StationState::Running, StationState::Pending, StationState::Pending],
        at: 0,
        paused: None,
        running: true,
    });
    let request = RecordRequest::of(RecordOpen::Record("routine.r1".to_owned()));
    let mut running = window_in(settings, request, Catalog::english());
    assert_eq!(running.header_reason(), Some(copy::ALREADY_RUNNING), "whoever started it");
    assert_eq!(act(&mut running, Target::HeaderAction), SettingsAction::None);
    let mut command = record("command.c1");
    assert_eq!(act(&mut command, Target::HeaderAction), SettingsAction::TestRecord("command.c1".to_owned()));
    let mut hive = window(RecordOpen::Hive("writing".to_owned()));
    assert_eq!(
        act(&mut hive, Target::HeaderAction),
        SettingsAction::Hive(super::HiveAction::BringForward("writing".to_owned()))
    );
}

#[test]
fn one_step_is_open_at_a_time_and_done_closes_the_window() {
    let mut view = record("routine.r1");
    assert_eq!(view.focus, Some(Target::StepRow(0)), "a step row takes the focus, never the name");
    act(&mut view, Target::StepRow(0));
    act(&mut view, Target::StepRow(1));
    assert_eq!(view.model.editor.view.expanded.as_deref(), Some("routine_step.r1.s2"));
    let rows = ids(&view);
    assert!(rows.contains(&RowId::Editor(EditorRow::StepActions(1))));
    assert!(!rows.contains(&RowId::Editor(EditorRow::StepActions(0))));
    assert_eq!(act(&mut view, Target::Done), SettingsAction::CloseRecord);
}

#[test]
fn a_focused_step_row_moves_duplicates_and_removes_by_its_keys() {
    let mut view = record("routine.r1");
    let up = view.step_row_key(0, false, true);
    assert_eq!(up.action, SettingsAction::None, "the first step goes no higher");
    let down = view.step_row_key(0, true, true);
    let moved = RecordEdit::MoveStep {
        routine: "routine.r1".to_owned(),
        step: "routine_step.r1.s1".to_owned(),
        down: true,
    };
    assert_eq!(edit_of(down.action), moved);
    assert_eq!(view.focus, Some(Target::StepRow(1)), "the focus goes with it");
    let copied = view.step_row_command(true);
    let duplicate = RecordEdit::DuplicateStep {
        routine: "routine.r1".to_owned(),
        step: "routine_step.r1.s2".to_owned(),
    };
    assert_eq!(edit_of(copied.action), duplicate);
    let SettingsAction::Record { edit, announce, .. } = view.step_row_command(false).action else {
        panic!("a record edit");
    };
    assert!(announce, "removing asks nothing and offers Undo");
    assert!(matches!(edit, RecordEdit::RemoveStep { .. }));
}

#[test]
fn esc_cancels_the_innermost_thing_and_never_closes_the_window() {
    let mut view = record("routine.r1");
    act(&mut view, Target::StepRow(0));
    act(&mut view, Target::KindChip(2));
    view.field = None;
    assert_eq!(view.model.editor.view.draft, Some(DraftKind::Run));
    view.record_escape();
    assert_eq!(view.model.editor.view.draft, None, "first the step being made");
    assert!(view.model.editor.view.expanded.is_some());
    view.record_escape();
    assert_eq!(view.model.editor.view.expanded, None, "then the open step");
    assert_eq!(view.focus, Some(Target::StepRow(0)));
    let last = view.record_escape();
    assert_eq!(last.action, SettingsAction::None, "then nothing, and the window stays");
    let delete = RowId::Editor(EditorRow::Delete);
    act(&mut view, Target::Button(delete));
    act(&mut view, Target::StepAction(0, super::StepAction::AddAfter));
    assert!(view.confirm.is_some());
    view.record_escape();
    assert!(view.confirm.is_none(), "a confirm goes before anything else");
    assert!(view.model.editor.view.after_chips.is_some());
    view.record_escape();
    assert!(view.model.editor.view.after_chips.is_none());
}

#[test]
fn esc_closes_a_confirm_before_a_half_made_step() {
    let mut view = record("routine.r1");
    act(&mut view, Target::KindChip(2));
    view.field = None;
    act(&mut view, Target::Button(RowId::Editor(EditorRow::Delete)));
    assert!(view.confirm.is_some() && view.model.editor.view.draft.is_some());
    view.record_escape();
    assert!(view.confirm.is_none());
    assert_eq!(view.model.editor.view.draft, Some(DraftKind::Run), "the step being made stays");
}

#[test]
fn delete_asks_first_and_only_an_armed_yes_deletes_the_routine() {
    let mut view = record("routine.r1");
    let delete = RowId::Editor(EditorRow::Delete);
    assert_eq!(act(&mut view, Target::Button(delete)), SettingsAction::None);
    assert_eq!(view.focus, Some(Target::ConfirmNo(delete)), "the focus opens on Cancel");
    assert_eq!(act(&mut view, Target::ConfirmYes(delete)), SettingsAction::None, "not armed yet");
    let later = Instant::now() + Duration::from_secs(2);
    let deleted = view.activate(Target::ConfirmYes(delete), later).action;
    assert_eq!(edit_of(deleted), RecordEdit::DeleteRoutine { routine: "routine.r1".to_owned() });
}
