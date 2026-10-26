//! The hives: their list on the Hives page, each a door to the editor
//! window, and the editor window's rows for the hive it holds: its name,
//! colour, mark and mode; its windows (the lead first, a way to rename one,
//! make another the lead or take one out, and "+ Add an open window"); its
//! arrangement for
//! the screens connected now drawn on the screen map, or the line saying it
//! was arranged for others, and the way to save where its windows stand;
//! its shortcut and the routine that reopens its closed windows; and Delete,
//! dimmed with its reason while a routine brings it forward. Every change
//! goes back to the application, which makes it a step of the bar's
//! history.

// Submodules.
mod draw;
mod hive_input;
mod map_draw;
mod member_field;
#[cfg(test)]
mod hive_editor_tests;

// -- Crate Imports --
use super::super::control_size::ControlSize;
use super::super::copy;
use super::super::model::SettingsModel;
use super::super::pages::Page;
use super::super::rows::{Control, RowId, RowSpec, row};
use super::model::HiveListing;
use crate::config::HiveMode;
use crate::locale::Catalog;
use crate::render::TextStyle;
use crate::ui::controls::{BUTTON_HEIGHT, FIELD_HEIGHT};
use crate::ui::copy::Phrase;

/// A hive as the editor shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HiveLine {
    pub id: String,
    pub name: String,
    /// Its colour as the record writes it: an object colour's name, or
    /// `#RRGGBB`.
    pub colour: Option<String>,
    /// Its mark as the bar draws it: its letters, or its own glyph's token.
    pub monogram: String,
    pub glyph: Option<String>,
    /// Its own mode; `None` follows the default.
    pub mode: Option<HiveMode>,
    pub members: Vec<MemberLine>,
    /// Where its members go on the screens connected now.
    pub zones: Vec<HiveZone>,
    /// It was arranged only for screens that are not connected now.
    pub arranged_elsewhere: bool,
    /// The routine that reopens its closed windows, by section.
    pub rebuild: Option<String>,
}

/// One member of a hive.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemberLine {
    pub id: String,
    /// The name it was given, else its window's title when it is open, else
    /// its label.
    pub title: String,
    /// The name it was given, and what it is called without one.
    pub name: Option<String>,
    pub label: String,
    pub open: bool,
    pub lead: bool,
    /// Its window by its handle's bits, while it is open.
    pub window: Option<isize>,
    /// Its hive's rebuild routine has no step that reopens it.
    pub no_step: bool,
}

/// Where a member goes: on the screen with this device name, as fractions
/// of its work area, left, top, width and height.
#[derive(Clone, Debug, PartialEq)]
pub struct HiveZone {
    /// The member, by its place in the hive's list.
    pub member: usize,
    pub screen: String,
    pub rect: [f32; 4],
}

/// What a hive editor change asks of the application, each one step.
#[derive(Clone, Debug, PartialEq)]
pub enum HiveAction {
    Rename { id: String, name: String },
    Colour { id: String, colour: String },
    Mode { id: String, mode: Option<HiveMode> },
    Lead { id: String, member: String },
    Remove { id: String, member: String },
    /// Give a member a name, or take its name away when it is empty.
    RenameMember { id: String, member: String, name: String },
    /// Add the open window with these handle bits, of this process.
    AddWindow { id: String, window: isize, process: u32 },
    /// The routine that reopens its closed windows, by section, or none.
    Rebuild { id: String, routine: Option<String> },
    /// Pick its own icon in Start's picker.
    Icon(String),
    SaveArrangement(String),
    BringForward(String),
    Delete(String),
}

/// The modes the editor's segmented choice offers, in its order.
const MODES: [Option<HiveMode>; 3] = [None, Some(HiveMode::OnlyThis), Some(HiveMode::OnTop)];

/// The hive the editor window holds, while the model still holds it.
pub(in crate::ui) fn open_hive(model: &SettingsModel) -> Option<&HiveLine> {
    let id = model.editor.view.hive.as_deref()?;
    model.hives.iter().find(|hive| hive.id == id)
}

/// The Hives page's list, before its defaults: a door to each hive's editor.
pub(in crate::ui) fn hive_rows(model: &SettingsModel) -> Vec<RowSpec> {
    if model.hives.is_empty() {
        return vec![row(RowId::NoHives, copy::NO_HIVES, None, Control::Note)];
    }
    (0..model.hives.len())
        .map(|index| RowSpec {
            id: RowId::HiveItem(index),
            ..HIVE_ITEM
        })
        .collect()
}

/// The editor window's rows for the hive it holds, in order.
pub(in crate::ui) fn record_rows(model: &SettingsModel) -> Vec<RowSpec> {
    let Some(hive) = open_hive(model).filter(|_| !model.editor.view.gone) else {
        return vec![row(RowId::HiveGone, copy::NAMED_STEP, None, Control::Note)];
    };
    let editor = Control::HiveEditor;
    let mut rows = vec![
        row(RowId::HiveName, copy::HIVE_NAME, None, editor),
        row(RowId::HiveColour, copy::HIVE_COLOUR, None, editor),
        row(RowId::HiveIcon, copy::HIVE_ICON, None, editor),
        row(RowId::HiveOwnMode, copy::HIVE_OWN_MODE, None, Control::Segmented(copy::HIVE_OWN_MODE_CHOICES)),
    ];
    rows.extend((0..hive.members.len()).map(|index| RowSpec {
        id: RowId::HiveMember(index),
        ..HIVE_MEMBER
    }));
    rows.push(row(RowId::HiveAddWindow, HIVE_ADD_WINDOW, None, editor));
    let listing = model.editor.view.listing;
    if listing == Some(HiveListing::AddWindow) {
        rows.push(row(RowId::HiveWindows, HIVE_ADD_WINDOW, None, Control::Choices));
    }
    rows.extend([
        row(RowId::HiveArrangement, copy::HIVE_ARRANGEMENT, None, editor),
        row(
            RowId::HiveSaveArrangement,
            copy::HIVE_SAVE_ARRANGEMENT,
            None,
            Control::Button(copy::HIVE_SAVE_ARRANGEMENT_BUTTON),
        ),
    ]);
    if let Some(index) = model.hive_hotkeys.iter().position(|hotkey| hotkey.id == hive.id) {
        rows.push(row(RowId::HiveHotkey(index), copy::HIVE_SHORTCUT, None, Control::Hotkey));
    }
    rows.push(row(RowId::HiveReopens, copy::HIVE_REOPENS, None, editor));
    if listing == Some(HiveListing::Reopens) {
        rows.push(row(RowId::HiveReopensList, copy::HIVE_REOPENS, None, Control::Choices));
    }
    rows.push(row(RowId::HiveDelete, copy::HIVE_DELETE, None, Control::Confirm(copy::DELETE_BUTTON)));
    rows
}

const HIVE_ITEM: RowSpec = row(RowId::HiveItem(0), copy::HIVE_ITEM, None, Control::Door(Page::Record));
const HIVE_MEMBER: RowSpec = row(RowId::HiveMember(0), copy::HIVE_MEMBER, None, Control::HiveEditor);
/// "+ Add an open window" sits with the hive's windows.
const HIVE_ADD_WINDOW: copy::RowCopy = copy::RowCopy {
    label: None,
    ..copy::HIVE_MEMBER
};

/// The description of a row the model makes, by its id.
pub(in crate::ui) fn model_spec(id: RowId) -> Option<RowSpec> {
    match id {
        RowId::HiveItem(index) => Some(RowSpec {
            id: RowId::HiveItem(index),
            ..HIVE_ITEM
        }),
        RowId::HiveMember(index) => Some(RowSpec {
            id: RowId::HiveMember(index),
            ..HIVE_MEMBER
        }),
        _ => None,
    }
}

/// The open hive's mode as the segmented choice shows it.
pub(in crate::ui) fn chosen_mode(model: &SettingsModel) -> Option<usize> {
    let hive = open_hive(model)?;
    MODES.iter().position(|mode| *mode == hive.mode)
}

/// A hive row's label and help, when the row is one of the editor's.
pub(in crate::ui) fn row_words(model: &SettingsModel, id: RowId, catalog: &Catalog) -> Option<(String, String)> {
    match id {
        RowId::HiveItem(index) => {
            let hive = model.hives.get(index)?;
            let count = Phrase::counted(copy::HIVE_ITEM_WINDOWS, hive.members.len());
            Some((hive.name.clone(), count.render(catalog)))
        }
        RowId::HiveMember(index) => {
            let member = open_hive(model)?.members.get(index)?;
            if model.editor.view.renaming.as_deref() == Some(member.id.as_str()) {
                let help = catalog.fill(copy::MEMBER_NAME_HELP, [&member.label]);
                return Some((member.title.clone(), help));
            }
            let note = match (member.lead, member.open, member.no_step) {
                (true, _, _) => copy::MEMBER_LEAD,
                (false, true, _) => copy::MEMBER_OPEN,
                (false, false, true) => copy::MEMBER_NO_STEP,
                (false, false, false) => copy::MEMBER_CLOSED,
            };
            Some((member.title.clone(), catalog.text(note).to_owned()))
        }
        RowId::HiveArrangement if open_hive(model)?.zones.is_empty() => {
            let line = match open_hive(model)?.arranged_elsewhere {
                true => copy::HIVE_OTHER_SCREENS,
                false => copy::HIVE_NO_ARRANGEMENT,
            };
            Some((catalog.text(copy::HIVE_ARRANGEMENT.label?).to_owned(), catalog.text(line).to_owned()))
        }
        RowId::HiveGone => Some((catalog.text(copy::GONE_HIVE).to_owned(), String::new())),
        RowId::HiveAddWindow | RowId::HiveWindows | RowId::HiveReopensList => Some((String::new(), String::new())),
        _ => None,
    }
}

/// Why a hive editor row waits, dimmed: Delete while a routine brings the
/// hive forward, as the engine refuses it.
pub(in crate::ui) fn row_reason(model: &SettingsModel, id: RowId, catalog: &Catalog) -> Option<String> {
    if id != RowId::HiveDelete {
        return None;
    }
    let target = format!("hive.{}", open_hive(model)?.id);
    let editor = &model.editor;
    let user = editor.records.routines.iter().find(|routine| {
        routine.steps.iter().any(|step| {
            step.keys.value("kind").is_some_and(|kind| kind.eq_ignore_ascii_case("hive"))
                && step.keys.value("target").is_some_and(|held| held.eq_ignore_ascii_case(&target))
        })
    })?;
    let name = editor
        .routines
        .iter()
        .find(|item| item.section == user.keys.section)
        .map_or_else(|| user.keys.section.clone(), |item| item.name.clone());
    Some(catalog.fill(copy::HIVE_IN_USE, [&name]))
}

/// The room a hive editor control takes, or `None` for a row that is not
/// one.
pub(in crate::ui) fn hive_control_size(
    model: &SettingsModel,
    spec: RowSpec,
    room: f32,
    measure: &dyn Fn(&str, TextStyle) -> f32,
    catalog: &Catalog,
) -> Option<ControlSize> {
    let button = |label| (measure(catalog.text(label), TextStyle::Caption) + 24.0).ceil();
    let beside = |width: f32| ControlSize {
        width: room.min(width),
        height: FIELD_HEIGHT,
        forced_wide: false,
    };
    let wide = |height: f32| ControlSize {
        width: room,
        height,
        forced_wide: true,
    };
    Some(match spec.id {
        RowId::HiveName => beside(draw::NAME_WIDTH),
        RowId::HiveColour => wide(draw::swatches_height(model, room)),
        RowId::HiveIcon => beside(draw::PLATE_WIDTH + 12.0 + button(copy::HIVE_ICON_BUTTON)),
        RowId::HiveMember(_) => beside(
            button(copy::RENAME_MEMBER_BUTTON) + 8.0 + button(copy::MAKE_LEAD_BUTTON) + 8.0 + button(copy::REMOVE_MEMBER_BUTTON),
        ),
        RowId::HiveAddWindow => wide(BUTTON_HEIGHT),
        RowId::HiveWindows => wide(draw::list_height(draw::addable_windows(model).len())),
        RowId::HiveReopens => {
            let name = measure(&draw::reopens_name(model, catalog), TextStyle::Body).ceil();
            beside(name + 12.0 + button(copy::CHOOSE_BUTTON))
        }
        RowId::HiveReopensList => wide(draw::list_height(draw::reopen_choices(model).len())),
        RowId::HiveArrangement => wide(draw::MAP_HEIGHT),
        _ => return None,
    })
}
