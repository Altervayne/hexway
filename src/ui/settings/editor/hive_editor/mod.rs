//! The hive editor on the Hives page: every hive listed, and the one opened
//! with its name, colour and mode, its members (the lead, the open ones, and
//! a way to make another the lead or take one out), its arrangement for the
//! screens connected now drawn on the screen map, and the ways to save where
//! its windows stand, bring it forward and delete it. Every change goes
//! back to the application, which makes it a step of the bar's history.

// Submodules.
mod draw;
#[cfg(test)]
mod hive_editor_tests;

// -- Crate Imports --
use super::super::SettingsView;
use super::super::control_size::ControlSize;
use super::super::copy;
use super::super::model::SettingsModel;
use super::super::outcome::{SettingsAction, SettingsOutcome};
use super::super::pages::Page;
use super::super::rows::{Control, RowId, RowSpec, row};
use super::super::target::Target;
use crate::config::HiveMode;
use crate::locale::Catalog;
use crate::render::TextStyle;
use crate::ui::controls::FIELD_HEIGHT;
use crate::ui::copy::Phrase;

/// A hive as the editor shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HiveLine {
    pub id: String,
    pub name: String,
    /// Its colour as the record writes it: an object colour's name, or
    /// `#RRGGBB`.
    pub colour: Option<String>,
    /// Its own mode; `None` follows the default.
    pub mode: Option<HiveMode>,
    pub members: Vec<MemberLine>,
    /// Where its members go on the screens connected now.
    pub zones: Vec<HiveZone>,
}

/// One member of a hive.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemberLine {
    pub id: String,
    /// Its window's title when it is open, else its app's name.
    pub title: String,
    pub open: bool,
    pub lead: bool,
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
    SaveArrangement(String),
    BringForward(String),
    Delete(String),
}

/// The modes the editor's segmented choice offers, in its order.
const MODES: [Option<HiveMode>; 3] = [None, Some(HiveMode::OnlyThis), Some(HiveMode::OnTop)];

/// The hive opened in the editor, while the model still holds it.
pub(in crate::ui) fn open_hive(model: &SettingsModel) -> Option<&HiveLine> {
    let id = model.editor.view.hive.as_deref()?;
    model.hives.iter().find(|hive| hive.id == id)
}

/// The rows the hive list and the open hive add to the Hives page, before
/// its defaults.
pub(in crate::ui) fn hive_rows(model: &SettingsModel) -> Vec<RowSpec> {
    let mut rows: Vec<RowSpec> = if model.hives.is_empty() {
        vec![row(RowId::NoHives, copy::NO_HIVES, None, Control::Note)]
    } else {
        (0..model.hives.len())
            .map(|index| RowSpec {
                id: RowId::HiveItem(index),
                ..HIVE_ITEM
            })
            .collect()
    };
    let Some(hive) = open_hive(model) else {
        return rows;
    };
    rows.extend([
        row(RowId::HiveName, copy::HIVE_NAME, None, Control::HiveEditor),
        row(RowId::HiveColour, copy::HIVE_COLOUR, None, Control::HiveEditor),
        row(
            RowId::HiveOwnMode,
            copy::HIVE_OWN_MODE,
            None,
            Control::Segmented(copy::HIVE_OWN_MODE_CHOICES),
        ),
        row(RowId::HiveDelete, copy::HIVE_DELETE, None, Control::Button(copy::HIVE_DELETE_BUTTON)),
    ]);
    rows.extend((0..hive.members.len()).map(|index| RowSpec {
        id: RowId::HiveMember(index),
        ..HIVE_MEMBER
    }));
    rows.extend([
        row(RowId::HiveArrangement, copy::HIVE_ARRANGEMENT, None, Control::HiveEditor),
        row(
            RowId::HiveSaveArrangement,
            copy::HIVE_SAVE_ARRANGEMENT,
            None,
            Control::Button(copy::HIVE_SAVE_ARRANGEMENT_BUTTON),
        ),
        row(
            RowId::HiveBringForward,
            copy::HIVE_BRING_FORWARD,
            None,
            Control::Button(copy::HIVE_BRING_FORWARD_BUTTON),
        ),
    ]);
    rows
}

const HIVE_ITEM: RowSpec = row(RowId::HiveItem(0), copy::HIVE_ITEM, None, Control::HiveEditor);
const HIVE_MEMBER: RowSpec = row(RowId::HiveMember(0), copy::HIVE_MEMBER, None, Control::HiveEditor);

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
            let note = match (member.lead, member.open) {
                (true, _) => copy::MEMBER_LEAD,
                (false, true) => copy::MEMBER_OPEN,
                (false, false) => copy::MEMBER_CLOSED,
            };
            Some((member.title.clone(), catalog.text(note).to_owned()))
        }
        RowId::HiveArrangement if open_hive(model)?.zones.is_empty() => Some((
            catalog.text(copy::HIVE_ARRANGEMENT.label?).to_owned(),
            catalog.text(copy::HIVE_NO_ARRANGEMENT).to_owned(),
        )),
        _ => None,
    }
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
        RowId::HiveItem(_) => beside(button(copy::EDIT_HIVE_BUTTON).max(button(copy::CLOSE_HIVE_BUTTON))),
        RowId::HiveName => beside(draw::NAME_WIDTH),
        RowId::HiveColour => wide(draw::swatches_height(model, room)),
        RowId::HiveMember(_) => {
            beside(button(copy::MAKE_LEAD_BUTTON) + 8.0 + button(copy::REMOVE_MEMBER_BUTTON))
        }
        RowId::HiveArrangement => wide(draw::MAP_HEIGHT),
        _ => return None,
    })
}

impl SettingsView {
    /// Show the Hives page with the hive `id` open in the editor.
    pub fn open_hive(&mut self, id: &str) {
        self.go_to(Page::Hives);
        self.model.editor.view.hive = Some(id.to_owned());
        self.pending_row = Some(RowId::HiveName);
    }

    /// What activating a hive editor target does; `None` for one that is
    /// not.
    pub(in crate::ui) fn hive_activate(&mut self, target: Target) -> Option<SettingsOutcome> {
        let act = |action| SettingsOutcome::action(SettingsAction::Hive(action));
        if let Target::Button(RowId::HiveItem(index)) = target {
            let id = self.model.hives.get(index)?.id.clone();
            let view = &mut self.model.editor.view;
            view.hive = if view.hive.as_deref() == Some(id.as_str()) {
                None
            } else {
                self.pending_row = Some(RowId::HiveName);
                Some(id)
            };
            return Some(SettingsOutcome::redraw(true));
        }
        let hive = open_hive(&self.model)?.clone();
        let id = hive.id.clone();
        Some(match target {
            Target::Line(RowId::HiveColour, index) => {
                let colour = draw::colour_choices(&self.model).get(index)?.clone();
                act(HiveAction::Colour { id, colour })
            }
            Target::Segment(RowId::HiveOwnMode, index) => {
                let mode = *MODES.get(index)?;
                if mode == hive.mode {
                    return Some(SettingsOutcome::unchanged());
                }
                act(HiveAction::Mode { id, mode })
            }
            Target::Line(RowId::HiveMember(index), action) => {
                let member = hive.members.get(index)?.id.clone();
                match action {
                    0 => act(HiveAction::Lead { id, member }),
                    _ => act(HiveAction::Remove { id, member }),
                }
            }
            Target::Button(RowId::HiveSaveArrangement) => act(HiveAction::SaveArrangement(id)),
            Target::Button(RowId::HiveBringForward) => act(HiveAction::BringForward(id)),
            Target::Button(RowId::HiveDelete) => act(HiveAction::Delete(id)),
            _ => return None,
        })
    }

    /// What the hive's name field holds when it takes the focus.
    pub(in crate::ui) fn hive_field_text(&self, row: RowId) -> Option<String> {
        (row == RowId::HiveName).then(|| open_hive(&self.model).map(|hive| hive.name.clone()))?
    }

    /// The change the hive's name field makes with `text`.
    pub(in crate::ui) fn apply_hive_field(&mut self, row: RowId, text: &str) -> Option<Option<SettingsOutcome>> {
        if row != RowId::HiveName {
            return None;
        }
        let hive = open_hive(&self.model)?;
        let name = text.trim();
        if name.is_empty() || name == hive.name {
            return Some(None);
        }
        let action = HiveAction::Rename {
            id: hive.id.clone(),
            name: name.to_owned(),
        };
        Some(Some(SettingsOutcome::action(SettingsAction::Hive(action))))
    }
}
