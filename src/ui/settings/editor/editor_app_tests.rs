//! An app step's field: it shows the app by its listed name, typing in it
//! lists the matching apps under it, and only a pick changes what opens.

use super::model::{AppChoice, EditorItem, EditorModel, RematchedStep};
use super::record_open::{RecordOpen, RecordRequest};
use super::record_rows;
use super::rows::{EditorRow, Field};
use crate::config::{BarStyle, RecordEdit, editor_records, store_from_text};
use crate::locale::Catalog;
use crate::ui::settings::SettingsView;
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model;
use std::time::Instant;

const FILE: &str = "\
[routine.r1]
name = Mail time
[routine_step.r1.s1]
order = 1
kind = open
target = app:Contoso.Mail!App
";

fn view() -> SettingsView {
    let store = store_from_text(FILE);
    let app = |name: &str, parsing_name: &str| AppChoice {
        name: name.to_owned(),
        parsing_name: parsing_name.to_owned(),
    };
    let mut settings = model();
    settings.editor = EditorModel {
        records: editor_records(&store),
        routines: vec![EditorItem {
            section: "routine.r1".to_owned(),
            name: "Mail time".to_owned(),
            line: String::new(),
            usable: true,
        }],
        apps: vec![
            app("Contoso Mail", "Contoso.Mail!App"),
            app("Contoso Maps", "Contoso.Maps!App"),
        ],
        ..EditorModel::default()
    };
    let request = RecordRequest::of(RecordOpen::Record("routine.r1".to_owned()));
    let mut view =
        SettingsView::record_window(settings, BarStyle::Premium, Catalog::english(), (request, false));
    view.activate(Target::StepRow(0), Instant::now());
    view
}

fn rows(view: &SettingsView) -> Vec<RowId> {
    record_rows(&view.model.editor)
        .iter()
        .map(|spec| spec.id)
        .collect()
}

#[test]
fn an_app_step_shows_its_app_by_name_and_never_as_a_path() {
    let view = view();
    let field = RowId::Editor(EditorRow::StepField(0, Field::App));
    assert!(rows(&view).contains(&field));
    let target = RowId::Editor(EditorRow::StepField(0, Field::Target));
    assert!(!rows(&view).contains(&target));
    assert_eq!(
        super::editor_text(&view.model.editor, field),
        "Contoso Mail"
    );
}

#[test]
fn a_step_re_matched_after_an_update_names_the_app_it_opens_and_keeps_what_it_stores() {
    let mut view = view();
    let field = RowId::Editor(EditorRow::StepField(0, Field::App));
    let row = RowId::Editor(EditorRow::Step(0));
    let says = |view: &SettingsView| {
        super::row_words(&view.model.editor, row, Catalog::english()).map(|(says, _)| says).unwrap_or_default()
    };
    view.model.editor.apps[0].parsing_name = "Contoso.Mail.2!App".to_owned();
    assert_eq!(super::editor_text(&view.model.editor, field), "Contoso.Mail!App", "no app stands for it");
    view.model.editor.rematched = vec![RematchedStep {
        section: "routine_step.r1.s1".to_owned(),
        parsing_name: "Contoso.Mail.2!App".to_owned(),
    }];
    assert_eq!(super::editor_text(&view.model.editor, field), "Contoso Mail");
    assert!(says(&view).contains("Contoso Mail"), "{}", says(&view));
    assert!(!says(&view).contains("Contoso.Mail"), "{}", says(&view));
    view.begin_field(Some(field));
    assert!(view.leave_field().is_none(), "showing it writes nothing");
    let step = view.model.editor.step(0).expect("the step");
    assert_eq!(step.keys.value("target"), Some("app:Contoso.Mail!App"));
}

#[test]
fn typing_lists_the_matching_apps_and_only_a_pick_changes_the_step() {
    let mut view = view();
    let field = RowId::Editor(EditorRow::StepField(0, Field::App));
    view.begin_field(Some(field));
    view.edit_field(|edit| edit.insert("maps"));
    let apps = RowId::Editor(EditorRow::Apps(Some(0)));
    assert!(
        rows(&view).contains(&apps),
        "the list shows under the field"
    );
    let left = view.leave_field();
    assert!(left.is_none(), "typing alone writes nothing");
    let outcome = view.activate(Target::Choice(apps, 0), Instant::now());
    let SettingsAction::Record { edit, .. } = outcome.action else {
        panic!("a record edit");
    };
    assert_eq!(
        edit,
        RecordEdit::SetKeys {
            record: "routine_step.r1.s1".to_owned(),
            keys: vec![("target".to_owned(), Some("app:Contoso.Maps!App".to_owned()))],
        }
    );
    assert!(!rows(&view).contains(&apps), "a pick closes the list");
}

#[test]
fn a_pick_names_the_app_drawn_even_when_the_list_changed_since() {
    let mut view = view();
    let field = RowId::Editor(EditorRow::StepField(0, Field::App));
    view.begin_field(Some(field));
    view.edit_field(|edit| edit.insert("contoso"));
    view.listed_apps = Some(vec![
        "Contoso.Mail!App".to_owned(),
        "Contoso.Maps!App".to_owned(),
    ]);
    view.model.editor.apps.insert(
        0,
        AppChoice {
            name: "Contoso Atlas".to_owned(),
            parsing_name: "Contoso.Atlas!App".to_owned(),
        },
    );
    let apps = RowId::Editor(EditorRow::Apps(Some(0)));
    let outcome = view.activate(Target::Choice(apps, 1), Instant::now());
    let SettingsAction::Record { edit, .. } = outcome.action else {
        panic!("a record edit");
    };
    assert_eq!(
        edit,
        RecordEdit::SetKeys {
            record: "routine_step.r1.s1".to_owned(),
            keys: vec![("target".to_owned(), Some("app:Contoso.Maps!App".to_owned()))],
        }
    );
}

#[test]
fn a_path_or_link_typed_in_the_app_field_opens_that_instead() {
    for (typed, written) in [
        (r"C:\Tools\mail.exe", r"path:C:\Tools\mail.exe"),
        ("https://mail.example", "url:https://mail.example"),
    ] {
        let mut view = view();
        let field = RowId::Editor(EditorRow::StepField(0, Field::App));
        view.begin_field(Some(field));
        view.edit_field(|edit| edit.insert(typed));
        let outcome = view.leave_field().expect("a typed path writes");
        let SettingsAction::Record { edit, .. } = outcome.action else {
            panic!("a record edit");
        };
        assert_eq!(
            edit,
            RecordEdit::SetKeys {
                record: "routine_step.r1.s1".to_owned(),
                keys: vec![("target".to_owned(), Some(written.to_owned()))],
            }
        );
        let apps = RowId::Editor(EditorRow::Apps(Some(0)));
        assert!(!rows(&view).contains(&apps), "the apps list closes");
    }
}
