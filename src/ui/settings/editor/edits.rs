//! The change each editor input makes, as a record edit and the words the
//! history names it by: a field typed and applied, a choice, a switch, a
//! pick from a list, a zone. A value that leaves a key at its default
//! removes the key rather than writing the default, so the file stays as the
//! person would have written it. An input that changes nothing makes none.

// -- Crate Imports --
use super::model::EditorModel;
use super::rows::{EditorRow, Field, field_label};
use super::step_kind::{StepKind, names_a_path, step_kind, typed_target};
use super::values::{FAILURES, SHOWS, STATES, TIMEOUTS, WAITS, editor_toggled, keys_of, offered_actions};
use super::words::open_name;
use crate::config::{RecordEdit, split_arguments};
use crate::locale::{Catalog, TextKey};
use crate::ui::copy::Phrase;
use crate::ui::settings::copy;
use crate::ui::settings::rows::RowId;

/// A change and the words the history names it by.
pub(in crate::ui) type Change = (RecordEdit, Phrase);

/// Keys to set (`Some`) or remove (`None`).
pub(super) type Keys = Vec<(String, Option<String>)>;

pub(super) fn set(key: &str, value: Option<String>) -> (String, Option<String>) {
    (key.to_owned(), value)
}

/// "Name of Start work": a field of the open record, as the history says it.
pub(super) fn field_step(model: &EditorModel, field: TextKey, catalog: &Catalog) -> Phrase {
    Phrase::new(copy::STEP_FIELD)
        .with_copy("field", field)
        .with("name", open_name(model, catalog))
}

fn keys_change(
    model: &EditorModel,
    id: RowId,
    keys: Keys,
    field: TextKey,
    catalog: &Catalog,
) -> Option<Change> {
    let record = keys_of(model, id)?.section.clone();
    let edit = RecordEdit::SetKeys { record, keys };
    Some((edit, field_step(model, field, catalog)))
}

/// The field a row edits and its label.
fn field_of(id: RowId) -> Option<(Field, TextKey)> {
    match id {
        RowId::Editor(EditorRow::Field(field) | EditorRow::StepField(_, field)) => {
            Some((field, field_label(field)))
        }
        _ => None,
    }
}

/// The change applying `text` to a field makes.
pub(in crate::ui) fn text_change(
    model: &EditorModel,
    id: RowId,
    text: &str,
    catalog: &Catalog,
) -> Option<Change> {
    let text = text.trim();
    let filled = (!text.is_empty()).then(|| text.to_owned());
    if id == RowId::Editor(EditorRow::Name) {
        let label = copy::NAME.label?;
        return keys_change(model, id, vec![set("name", filled)], label, catalog);
    }
    let (field, label) = field_of(id)?;
    let keys = keys_of(model, id)?;
    let changed = match field {
        Field::Target => {
            let value = filled.map(|text| match step_kind(keys) {
                StepKind::OpenApp => format!("app:{text}"),
                _ => typed_target(&text),
            });
            vec![set("target", value)]
        }
        Field::App if names_a_path(text) => vec![set("target", Some(typed_target(text)))],
        Field::Program => vec![set("program", filled)],
        Field::Folder => vec![set("folder", filled)],
        Field::Query => vec![set("query", filled)],
        Field::Process => vec![set("match_process", filled)],
        Field::Title => match filled {
            Some(title) => vec![
                set("title_rule", Some("contains".to_owned())),
                set("title", Some(title)),
            ],
            None => vec![set("title_rule", None), set("title", None)],
        },
        Field::Arguments => {
            let record = keys.section.clone();
            let edit = RecordEdit::SetArguments {
                record,
                arguments: split_arguments(text),
            };
            return Some((edit, field_step(model, label, catalog)));
        }
        _ => return None,
    };
    keys_change(model, id, changed, label, catalog)
}

/// The change choosing option `index` of a choice makes.
pub(in crate::ui) fn option_change(
    model: &EditorModel,
    id: RowId,
    index: usize,
    catalog: &Catalog,
) -> Option<Change> {
    let (field, label) = field_of(id)?;
    let token = |values: &[&str], default: usize| {
        let value = values.get(index)?;
        Some((index != default).then(|| (*value).to_owned()))
    };
    let changed = match field {
        Field::Show => vec![set("window", token(&SHOWS, 0)?)],
        Field::State => vec![set("state", token(&STATES, usize::MAX)?)],
        Field::OnFailure => vec![set("on_failure", token(&FAILURES, 0)?)],
        Field::Timeout => vec![set("timeout_ms", Some(TIMEOUTS.get(index)?.to_string()))],
        Field::Wait if index == WAITS.len() => vec![
            set("wait", Some("window".to_owned())),
            set("milliseconds", None),
        ],
        Field::Wait => vec![
            set("milliseconds", Some(WAITS.get(index)?.to_string())),
            set("wait", None),
        ],
        _ => return None,
    };
    keys_change(model, id, changed, label, catalog)
}

/// The change flipping a switch or checkbox makes.
pub(in crate::ui) fn toggle_change(
    model: &EditorModel,
    id: RowId,
    catalog: &Catalog,
) -> Option<Change> {
    let (field, label) = field_of(id)?;
    let on = !editor_toggled(model, id);
    let keys = keys_of(model, id)?;
    let changed = match field {
        Field::Elevated => vec![set("elevated", on.then(|| "true".to_owned()))],
        Field::AskFirst => vec![set("ask_first", on.then(|| "true".to_owned()))],
        Field::WaitForWindow => {
            let default = step_kind(keys).waits_by_default(keys);
            let value = if on { "window" } else { "none" };
            vec![set("wait", (on != default).then(|| value.to_owned()))]
        }
        Field::IfOpen => {
            let value = if on { "another" } else { "use" };
            vec![set("if_open", Some(value.to_owned()))]
        }
        _ => return None,
    };
    keys_change(model, id, changed, label, catalog)
}

/// The change picking choice `index` of a list makes: a step's command,
/// action or hive, or the window a matcher is filled from. A captured window
/// replaces the matcher whole, so what it held before cannot keep it from
/// matching the window picked.
pub(in crate::ui) fn choice_change(
    model: &EditorModel,
    id: RowId,
    index: usize,
    catalog: &Catalog,
) -> Option<Change> {
    if let RowId::Editor(EditorRow::Windows(_)) = id {
        let window = model.windows.get(index)?;
        let keys = vec![
            set(
                "match_process",
                Some(window.process.clone()).filter(|text| !text.is_empty()),
            ),
            set("match_aumid", window.app_user_model_id.clone()),
            set("match_explorer_folder", window.explorer_folder.clone()),
            set("match_process_path", None),
            set("match_class", None),
            set("title", None),
            set("title_rule", None),
        ];
        return keys_change(model, id, keys, field_label(Field::Capture), catalog);
    }
    let (field, label) = field_of(id)?;
    let changed = match field {
        Field::Action => vec![set(
            "action",
            Some(offered_actions(model, id).get(index)?.token.to_owned()),
        )],
        Field::Command => vec![set(
            "target",
            Some(model.runnable_commands().get(index)?.section.clone()),
        )],
        Field::Hive => vec![set(
            "target",
            Some(format!("hive.{}", model.hives.get(index)?.id)),
        )],
        _ => return None,
    };
    keys_change(model, id, changed, label, catalog)
}

/// The change picking the app `parsing_name` makes: the step or command
/// opens that app.
pub(in crate::ui) fn app_change(
    model: &EditorModel,
    id: RowId,
    parsing_name: &str,
    catalog: &Catalog,
) -> Option<Change> {
    let target = format!("app:{parsing_name}");
    if keys_of(model, id)?.value("target") == Some(target.as_str()) {
        return None;
    }
    let keys = vec![set("target", Some(target))];
    keys_change(model, id, keys, field_label(Field::App), catalog)
}

/// The change leaving a step's window where the app puts it.
pub(in crate::ui) fn unplace_change(
    model: &EditorModel,
    index: usize,
    catalog: &Catalog,
) -> Option<Change> {
    let id = RowId::Editor(EditorRow::StepField(index, Field::Place));
    let keys = vec![set("zone", None), set("rect", None), set("screen", None)];
    keys_change(model, id, keys, field_label(Field::Place), catalog)
}

/// "Place of Start work": a step's placement, as the history says it.
pub(in crate::ui) fn place_step_label(model: &EditorModel, catalog: &Catalog) -> Phrase {
    field_step(model, field_label(Field::Place), catalog)
}
