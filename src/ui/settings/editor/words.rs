//! What the editors' rows say from the model: an item's name and the line
//! Start shows for it, a step's sentence ("2. Open F:\Dev\hexway") and its
//! details (where its window goes, how long it waits, what a failure does),
//! and the lines of a field whose help depends on the step.

// -- Crate Imports --
use super::model::DraftKind;
use super::model::EditorModel;
use super::record_open::RecordOpen;
use super::rows::{EditorRow, Field, field_label};
use super::step_kind::{StepKind, bare_target, step_kind};
use crate::config::RecordKeys;
use crate::locale::{Catalog, TextKey};
use crate::ui::copy::{builtin_name, routine_name, seconds_text};
use crate::ui::settings::copy;
use crate::ui::settings::rows::RowId;

/// Every zone's name, by token.
const ZONE_NAMES: [(&str, TextKey); 15] = [
    ("left_half", TextKey::new("editor.zone.left_half")),
    ("right_half", TextKey::new("editor.zone.right_half")),
    ("top_half", TextKey::new("editor.zone.top_half")),
    ("bottom_half", TextKey::new("editor.zone.bottom_half")),
    ("left_third", TextKey::new("editor.zone.left_third")),
    ("center_third", TextKey::new("editor.zone.center_third")),
    ("right_third", TextKey::new("editor.zone.right_third")),
    (
        "left_two_thirds",
        TextKey::new("editor.zone.left_two_thirds"),
    ),
    (
        "right_two_thirds",
        TextKey::new("editor.zone.right_two_thirds"),
    ),
    ("top_left", TextKey::new("editor.zone.top_left")),
    ("top_right", TextKey::new("editor.zone.top_right")),
    ("bottom_left", TextKey::new("editor.zone.bottom_left")),
    ("bottom_right", TextKey::new("editor.zone.bottom_right")),
    ("maximized", TextKey::new("editor.zone.maximized")),
    ("centered", TextKey::new("editor.zone.centered")),
];

/// A zone's name, by token.
pub(in crate::ui) fn zone_name(zone: &str) -> Option<TextKey> {
    ZONE_NAMES
        .iter()
        .find(|(token, _)| token.eq_ignore_ascii_case(zone))
        .map(|(_, name)| *name)
}

/// A row's label and help when the model words them; `None` for a row with
/// words of its own.
pub(in crate::ui) fn row_words(
    model: &EditorModel,
    id: RowId,
    catalog: &Catalog,
) -> Option<(String, String)> {
    match id {
        RowId::EditorItem(index) => {
            let item = model.items().nth(index)?;
            Some((item.name.clone(), item.line.clone()))
        }
        RowId::Editor(EditorRow::Step(index)) => {
            let step = model.step(index)?;
            let says = step_says(model, &step.keys, step.readable, catalog);
            let paused = model.open_run().and_then(|run| run.paused.clone().filter(|_| run.at == index));
            Some((says, paused.unwrap_or_else(|| step_details(&step.keys, catalog))))
        }
        RowId::Editor(
            EditorRow::Windows(_)
            | EditorRow::DraftApps
            | EditorRow::Apps(_)
            | EditorRow::Pause(_)
            | EditorRow::StepActions(_),
        ) => Some((String::new(), String::new())),
        RowId::Editor(EditorRow::Gone) => {
            let routine = model.view.window.as_ref().is_some_and(|open| open.is_routine());
            let gone = if routine { copy::GONE_ROUTINE } else { copy::GONE_COMMAND };
            Some((catalog.text(gone).to_owned(), String::new()))
        }
        RowId::Editor(EditorRow::AddStep) if model.open_routine().is_none_or(|routine| routine.steps.is_empty()) => {
            Some((catalog.text(copy::NO_STEPS).to_owned(), String::new()))
        }
        RowId::Editor(EditorRow::Name) => {
            let help = if model.view.first_open { copy::FIRST_OPEN } else { copy::NAME_HELP };
            Some((catalog.text(copy::NAME.label?).to_owned(), catalog.text(help).to_owned()))
        }
        RowId::Editor(EditorRow::Draft) => {
            let draft = model
                .view
                .draft
                .or(model.view.kind_change.map(DraftKind::Command))?;
            let help = match draft {
                DraftKind::OpenApp => copy::DRAFT_APP_HELP,
                DraftKind::Run | DraftKind::Command(1) => copy::DRAFT_RUN_HELP,
                DraftKind::Command(3) => copy::DRAFT_SEARCH_HELP,
                draft if draft.picks() => copy::DRAFT_COMMAND_HELP,
                _ => copy::DRAFT_PATH_HELP,
            };
            let label = match draft {
                DraftKind::Command(0) => field_label(Field::Target),
                DraftKind::Command(1) => field_label(Field::Program),
                DraftKind::Command(2) => field_label(Field::Action),
                DraftKind::Command(_) => field_label(Field::Query),
                _ => copy::DRAFT.label?,
            };
            Some((
                catalog.text(label).to_owned(),
                catalog.text(help).to_owned(),
            ))
        }
        RowId::Editor(EditorRow::StepField(index, Field::IfOpen)) => {
            let step = model.step(index)?;
            let label = catalog.text(field_label(Field::IfOpen));
            Some(match step.keys.value("if_open") {
                Some(value) if value.eq_ignore_ascii_case("skip") => {
                    (label.to_owned(), catalog.text(copy::IF_OPEN_SKIP).to_owned())
                }
                Some(_) => (label.to_owned(), String::new()),
                None => (catalog.fill(copy::DEFAULT_MARK, [label]), String::new()),
            })
        }
        _ => None,
    }
}

/// What a step does, as one sentence.
pub(in crate::ui) fn step_says(
    model: &EditorModel,
    keys: &RecordKeys,
    readable: bool,
    catalog: &Catalog,
) -> String {
    if !readable {
        return catalog.text(copy::SAYS_UNREADABLE).to_owned();
    }
    let kind = step_kind(keys);
    match kind {
        StepKind::OpenPath | StepKind::OpenLink => {
            catalog.fill(copy::SAYS_OPEN, [&bare_target(keys)])
        }
        StepKind::OpenApp => {
            let name = super::values::app_name_of(model, &bare_target(keys));
            catalog.fill(copy::SAYS_OPEN, [&name])
        }
        StepKind::Run => {
            let program = keys.value("program").unwrap_or_default();
            catalog.fill(copy::SAYS_RUN, [program])
        }
        StepKind::Command => {
            let target = keys.value("target").unwrap_or_default();
            let name = model
                .commands
                .iter()
                .find(|command| command.section.eq_ignore_ascii_case(target))
                .map_or(target.to_owned(), |command| command.name.clone());
            catalog.fill(copy::SAYS_COMMAND, [&name])
        }
        StepKind::Action => {
            let action = keys.value("action").unwrap_or_default();
            builtin_name(action).map_or(action.to_owned(), |name| catalog.text(name).to_owned())
        }
        StepKind::Hive => {
            let target = keys.value("target").unwrap_or_default();
            let id = target.split_once('.').map_or("", |(_, id)| id);
            let name = model
                .hives
                .iter()
                .find(|hive| hive.id.eq_ignore_ascii_case(id))
                .map_or(target.to_owned(), |hive| hive.name.clone());
            catalog.fill(copy::SAYS_HIVE, [&name])
        }
        StepKind::Wait if keys.value("wait") == Some("window") => {
            catalog.text(copy::SAYS_WAIT_WINDOW).to_owned()
        }
        StepKind::Wait => {
            let milliseconds = keys
                .value("milliseconds")
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or(0);
            catalog.fill(copy::SAYS_WAIT, [&seconds_text(milliseconds, catalog)])
        }
        StepKind::Unknown => catalog.text(copy::SAYS_UNREADABLE).to_owned(),
    }
}

/// A step's details: where its window goes, how long it may take, and what
/// a failure does when that is not pausing to ask.
fn step_details(keys: &RecordKeys, catalog: &Catalog) -> String {
    let mut details: Vec<String> = Vec::new();
    if let Some(zone) = keys.value("zone").and_then(zone_name) {
        let screen = screen_name(keys.value("screen"));
        details.push(catalog.fill(
            copy::DETAIL_PLACED,
            [catalog.text(zone), catalog.text(screen)],
        ));
    }
    if let Some(timeout) = keys
        .value("timeout_ms")
        .and_then(|value| value.parse::<u32>().ok())
    {
        details.push(catalog.fill(copy::DETAIL_WAITS, [&seconds_text(timeout, catalog)]));
    }
    match keys
        .value("on_failure")
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("skip") => details.push(catalog.text(copy::DETAIL_SKIPS).to_owned()),
        Some("stop") => details.push(catalog.text(copy::DETAIL_STOPS).to_owned()),
        _ => {}
    }
    crate::ui::copy::list_text(&details, catalog)
}

/// The screen a step's `screen` names, in words.
pub(in crate::ui) fn screen_name(screen: Option<&str>) -> TextKey {
    match screen.map(str::to_ascii_lowercase).as_deref() {
        None | Some("main") => copy::SCREEN_MAIN,
        Some("active") => copy::SCREEN_ACTIVE,
        Some("left") => copy::SCREEN_LEFT,
        Some("right") => copy::SCREEN_RIGHT,
        Some("above") => copy::SCREEN_ABOVE,
        Some("below") => copy::SCREEN_BELOW,
        Some(_) => copy::SCREEN_REMEMBERED,
    }
}

/// The open record's name as the history names it.
pub(in crate::ui) fn open_name(model: &EditorModel, catalog: &Catalog) -> String {
    routine_name(model.open_name().unwrap_or_default(), catalog)
}

/// The name the editor window shows for the routine or command it holds:
/// its own, or what a new one is called until it is written.
pub(in crate::ui) fn record_name(model: &EditorModel, catalog: &Catalog) -> String {
    if let Some(name) = model.open_name() {
        return routine_name(name, catalog);
    }
    match &model.view.window {
        Some(RecordOpen::NewCommand) => catalog.text(copy::NEW_COMMAND.label.unwrap_or(copy::NEW_ROUTINE_NAME)).to_owned(),
        _ => catalog.text(copy::NEW_ROUTINE_NAME).to_owned(),
    }
}

/// Why a row of the editor window waits, dimmed: the Shortcut of a routine
/// not written yet, which has nothing to hold it; the open command's Delete
/// while a routine runs it, as the engine refuses it.
pub(in crate::ui) fn row_reason(model: &EditorModel, id: RowId, catalog: &Catalog) -> Option<String> {
    if id == RowId::Editor(EditorRow::Hotkey) && model.view.selected.is_none() {
        return Some(catalog.text(copy::NAME_FIRST).to_owned());
    }
    if id != RowId::Editor(EditorRow::Delete) {
        return None;
    }
    let command = model.open_command()?;
    let user = model.records.routine_running(&command.section)?;
    let name = model
        .routines
        .iter()
        .find(|item| item.section == user.keys.section)
        .map_or_else(|| user.keys.section.clone(), |item| item.name.clone());
    Some(catalog.fill(copy::REFUSED_IN_USE, [&name]))
}
