//! What each editor row shows, read from the open record's keys as written:
//! the option a choice has, whether a switch is on (a step's effective
//! default when its key is not written), and the text a field holds.

// -- Crate Imports --
use super::model::{ActionChoice, DraftKind, EditorModel};
use super::rows::{EditorRow, Field};
use super::step_kind::{bare_target, step_kind};
use super::zones::template_of;
use crate::config::{RecordKeys, join_arguments};
use crate::ui::settings::rows::RowId;

/// The kinds a command can be, in the kind choices' order.
pub(in crate::ui) const COMMAND_KINDS: [&str; 4] = ["open", "run", "action", "search"];
pub(in crate::ui) const SHOWS: [&str; 3] = ["normal", "terminal", "hidden"];
pub(in crate::ui) const STATES: [&str; 3] = ["normal", "maximized", "minimized"];
pub(in crate::ui) const FAILURES: [&str; 3] = ["ask", "skip", "stop"];
pub(in crate::ui) const TIMEOUTS: [u32; 5] = [5_000, 15_000, 30_000, 60_000, 120_000];
pub(in crate::ui) const WAITS: [u32; 6] = [500, 1_000, 2_000, 5_000, 10_000, 30_000];

/// The keys a row's field belongs to: the open command's, or a step's.
pub(in crate::ui) fn keys_of(model: &EditorModel, id: RowId) -> Option<&RecordKeys> {
    match id {
        RowId::Editor(
            EditorRow::StepField(index, _)
            | EditorRow::Windows(index)
            | EditorRow::Apps(Some(index)),
        ) => model.step(index).map(|step| &step.keys),
        RowId::Editor(EditorRow::Name) => match model.open_routine() {
            Some(routine) => Some(&routine.keys),
            None => model.open_command(),
        },
        RowId::Editor(_) => model.open_command(),
        _ => None,
    }
}

/// The actions row `id` offers: not one whose module is not added, but the
/// one held already stays, so opening or saving a step changes nothing of it.
pub(in crate::ui) fn offered_actions(model: &EditorModel, id: RowId) -> Vec<&ActionChoice> {
    let held = keys_of(model, id).and_then(|keys| keys.value("action")).unwrap_or_default();
    model.actions.iter().filter(|action| action.not_added.is_none() || action.token.eq_ignore_ascii_case(held)).collect()
}

fn place_of<Value: PartialEq>(values: &[Value], value: &Value) -> Option<usize> {
    values.iter().position(|held| held == value)
}

fn token_place(values: &[&str], value: Option<&str>, absent: usize) -> Option<usize> {
    match value {
        None => Some(absent),
        Some(value) => values
            .iter()
            .position(|held| held.eq_ignore_ascii_case(value)),
    }
}

/// The option chosen in an editor row's choice.
pub(in crate::ui) fn editor_chosen(model: &EditorModel, id: RowId) -> Option<usize> {
    let RowId::Editor(row) = id else {
        return None;
    };
    if row == EditorRow::Kind {
        if let Some(kind) = model.view.kind_change {
            return Some(kind);
        }
        if let Some(DraftKind::Command(kind)) = model.view.draft {
            return Some(kind);
        }
        let kind = model.open_command()?.value("kind")?;
        return COMMAND_KINDS
            .iter()
            .position(|held| held.eq_ignore_ascii_case(kind));
    }
    if row == EditorRow::Stage {
        return Some(model.view.stage_template);
    }
    let keys = keys_of(model, id)?;
    let field = match row {
        EditorRow::Field(field) | EditorRow::StepField(_, field) => field,
        _ => return None,
    };
    match field {
        Field::Show => token_place(&SHOWS, keys.value("window"), 0),
        Field::State => keys
            .value("state")
            .and_then(|state| token_place(&STATES, Some(state), 0)),
        Field::OnFailure => token_place(&FAILURES, keys.value("on_failure"), 0),
        Field::Timeout => {
            let elevated = keys.value("elevated").is_some_and(|value| value == "true");
            let default = if elevated { 60_000 } else { 15_000 };
            let timeout = keys
                .value("timeout_ms")
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or(default);
            place_of(&TIMEOUTS, &timeout)
        }
        Field::Wait if keys.value("wait") == Some("window") => Some(WAITS.len()),
        Field::Wait => {
            let milliseconds = keys.value("milliseconds")?.parse::<u32>().ok()?;
            place_of(&WAITS, &milliseconds)
        }
        Field::Place => Some(template_of(keys.value("zone"))),
        _ => None,
    }
}

/// Whether an editor row's switch or checkbox is on.
pub(in crate::ui) fn editor_toggled(model: &EditorModel, id: RowId) -> bool {
    let Some(keys) = keys_of(model, id) else {
        return false;
    };
    let flag = |key: &str| {
        keys.value(key)
            .is_some_and(|value| value.eq_ignore_ascii_case("true"))
    };
    match id {
        RowId::Editor(
            EditorRow::Field(Field::Elevated) | EditorRow::StepField(_, Field::Elevated),
        ) => flag("elevated"),
        RowId::Editor(
            EditorRow::Field(Field::AskFirst) | EditorRow::StepField(_, Field::AskFirst),
        ) => flag("ask_first"),
        RowId::Editor(EditorRow::StepField(_, Field::WaitForWindow)) => match keys.value("wait") {
            Some(wait) => wait.eq_ignore_ascii_case("window"),
            None => step_kind(keys).waits_by_default(keys),
        },
        RowId::Editor(EditorRow::StepField(_, Field::IfOpen)) => match keys.value("if_open") {
            Some(value) => value.eq_ignore_ascii_case("another"),
            None => !keys.arguments().is_empty(),
        },
        _ => false,
    }
}

/// Let the apps list follow `text`, typed in the field of `row`: the field
/// of what is being made, or an app field, which picks for its record.
pub(in crate::ui) fn follow_typing(model: &mut EditorModel, row: RowId, text: &str) {
    match row {
        RowId::Editor(EditorRow::Draft) => model.view.filter = text.to_owned(),
        RowId::Editor(EditorRow::Name) => model.view.named = true,
        RowId::Editor(EditorRow::Field(Field::App) | EditorRow::StepField(_, Field::App)) => {
            let section = keys_of(model, row).map(|keys| keys.section.clone());
            model.view.filter = text.to_owned();
            model.view.choosing_app = section;
        }
        _ => {}
    }
}

/// The name of the app the record `keys` opens: as listed, by its new entry
/// when an update left the stored one off the list, or the stored name
/// itself for an app not installed here.
pub(in crate::ui) fn app_name_of(model: &EditorModel, keys: &RecordKeys) -> String {
    let stored = bare_target(keys);
    let rematched = model.rematched.iter().find(|step| step.section.eq_ignore_ascii_case(&keys.section));
    let opened = rematched.map_or(stored.as_str(), |step| step.parsing_name.as_str());
    let listed = model.apps.iter().find(|app| app.parsing_name.eq_ignore_ascii_case(opened));
    listed.map(|app| app.name.clone()).unwrap_or(stored)
}

/// The text an editor row's field shows when it takes the focus.
pub(in crate::ui) fn editor_text(model: &EditorModel, id: RowId) -> String {
    let Some(keys) = keys_of(model, id) else {
        return String::new();
    };
    let value = |key: &str| keys.value(key).unwrap_or_default().to_owned();
    let field = match id {
        RowId::Editor(EditorRow::Name) => return value("name"),
        RowId::Editor(EditorRow::Field(field) | EditorRow::StepField(_, field)) => field,
        _ => return String::new(),
    };
    match field {
        Field::Target => bare_target(keys),
        Field::App => app_name_of(model, keys),
        Field::Program => value("program"),
        Field::Folder => value("folder"),
        Field::Query => value("query"),
        Field::Arguments => join_arguments(&keys.arguments()),
        Field::Process => value("match_process"),
        Field::Title => value("title"),
        _ => String::new(),
    }
}
