//! The step or command being made, finished: a typed text or a pick makes
//! it whole, and it is written then as one step, a new step after the step
//! its chips were under or at the end, a new command, or a command's change
//! of kind (the old kind's keys out, the new kind's in). A wait step is
//! written at once.

// -- Crate Imports --
use super::edits::{Change, Keys, field_step, set};
use super::model::{DraftKind, EditorModel};
use super::rows::EditorRow;
use super::step_kind::typed_target;
use super::values::offered_actions;
use super::words::open_name;
use crate::config::{RecordEdit, RecordKeys};
use crate::locale::Catalog;
use crate::ui::copy::Phrase;
use crate::ui::settings::copy;
use crate::ui::settings::rows::RowId;

/// The keys of what a command of the kind at `kind` runs, which a change of
/// kind takes out. "Ask first" is the person's, whatever the kind: it stays.
fn kind_keys(keys: &RecordKeys) -> Keys {
    const OWNED: [&str; 7] = [
        "target", "program", "folder", "window", "elevated", "action", "query",
    ];
    let mut removed: Keys = OWNED.iter().map(|key| set(key, None)).collect();
    removed.extend(keys.argument_keys().into_iter().map(|key| (key, None)));
    removed
}

/// The keys a whole new step or command of `draft` holds, from `value`.
pub(super) fn draft_keys(draft: DraftKind, value: String) -> Vec<(String, String)> {
    let pair = |key: &str, value: String| (key.to_owned(), value);
    match draft {
        DraftKind::OpenPath | DraftKind::Command(0) => {
            vec![
                pair("kind", "open".to_owned()),
                pair("target", typed_target(&value)),
            ]
        }
        DraftKind::OpenApp => vec![
            pair("kind", "open".to_owned()),
            pair("target", format!("app:{value}")),
        ],
        DraftKind::Run | DraftKind::Command(1) => {
            vec![pair("kind", "run".to_owned()), pair("program", value)]
        }
        DraftKind::StepCommand => vec![pair("kind", "command".to_owned()), pair("target", value)],
        DraftKind::StepAction | DraftKind::Command(2) => {
            vec![pair("kind", "action".to_owned()), pair("action", value)]
        }
        DraftKind::StepHive => vec![pair("kind", "hive".to_owned()), pair("target", value)],
        DraftKind::Command(_) => vec![pair("kind", "search".to_owned()), pair("query", value)],
    }
}

/// The change finishing the step or command being made with `value`: a
/// typed text, or what a pick stands for.
pub(in crate::ui) fn draft_change(
    model: &EditorModel,
    value: String,
    catalog: &Catalog,
) -> Option<Change> {
    if value.trim().is_empty() {
        return None;
    }
    let value = value.trim().to_owned();
    if let Some(kind) = model.view.kind_change {
        let command = model.open_command()?;
        let mut keys = kind_keys(command);
        for (key, value) in draft_keys(DraftKind::Command(kind), value) {
            keys.retain(|(held, _)| *held != key);
            keys.push((key, Some(value)));
        }
        let edit = RecordEdit::SetKeys {
            record: command.section.clone(),
            keys,
        };
        return Some((edit, field_step(model, copy::KIND.label?, catalog)));
    }
    let draft = model.view.draft?;
    if let DraftKind::Command(_) = draft {
        let keys = draft_keys(draft, value.clone());
        let edit = RecordEdit::NewCommand { keys };
        return Some((
            edit,
            Phrase::new(copy::STEP_NEW_COMMAND).with("name", value),
        ));
    }
    add_step_change(model, draft_keys(draft, value), catalog)
}

/// The change adding a whole step of `keys` to the open routine, after the
/// step the view names or at the end.
pub(in crate::ui) fn add_step_change(
    model: &EditorModel,
    keys: Vec<(String, String)>,
    catalog: &Catalog,
) -> Option<Change> {
    let routine = model.open_routine()?;
    let edit = RecordEdit::AddStep {
        routine: routine.keys.section.clone(),
        after: model.view.insert_after.clone(),
        keys,
    };
    Some((
        edit,
        Phrase::new(copy::STEP_ADD).with("name", open_name(model, catalog)),
    ))
}

/// What the draft's pick at `index` stands for; for an app, `listed_app`,
/// the app listed there.
pub(in crate::ui) fn draft_pick(
    model: &EditorModel,
    index: usize,
    listed_app: Option<String>,
) -> Option<String> {
    let draft = model
        .view
        .draft
        .or(model.view.kind_change.map(DraftKind::Command))?;
    match draft {
        DraftKind::OpenApp => listed_app,
        DraftKind::StepCommand => model.runnable_commands().get(index).map(|item| item.section.clone()),
        DraftKind::StepAction | DraftKind::Command(2) => offered_actions(model, RowId::Editor(EditorRow::Draft))
            .get(index)
            .map(|action| action.token.to_owned()),
        DraftKind::StepHive => model
            .hives
            .get(index)
            .map(|hive| format!("hive.{}", hive.id)),
        _ => None,
    }
}

/// The keys of a new wait step: one second, written at once.
pub(in crate::ui) fn wait_keys() -> Vec<(String, String)> {
    vec![
        ("kind".to_owned(), "wait".to_owned()),
        ("milliseconds".to_owned(), "1000".to_owned()),
    ]
}
