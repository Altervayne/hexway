//! What the hive editor's controls ask for: a door on the Hives page opens
//! its hive in the editor window; in the window, a colour, the mode, a
//! member's buttons, Icon..., a window added from the list, the routine
//! that reopens closed windows, Save, and Delete behind its confirm (none
//! while a routine brings the hive forward); and the name's field.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::super::SettingsView;
use super::super::super::outcome::{SettingsAction, SettingsOutcome};
use super::super::super::rows::RowId;
use super::super::super::target::Target;
use super::super::model::HiveListing;
use super::super::record_open::{RecordOpen, RecordRequest};
use super::draw::reopen_choices;
use super::{HiveAction, MODES, draw, open_hive, row_reason};
use crate::ui::start::Arming;

impl SettingsView {
    /// What activating a hive editor target does; `None` for one that is
    /// not.
    pub(in crate::ui) fn hive_activate(&mut self, target: Target, began: Instant) -> Option<SettingsOutcome> {
        let act = |action| SettingsOutcome::action(SettingsAction::Hive(action));
        if let Target::Button(RowId::HiveItem(index)) = target {
            let id = self.model.hives.get(index)?.id.clone();
            let request = RecordRequest::of(RecordOpen::Hive(id));
            return Some(SettingsOutcome::action(SettingsAction::OpenRecord(request)));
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
                    RENAME => self.begin_member_rename(index),
                    _ => act(HiveAction::Remove { id, member }),
                }
            }
            Target::Button(RowId::HiveIcon) => act(HiveAction::Icon(id)),
            Target::Button(RowId::HiveAddWindow) => self.toggle_listing(HiveListing::AddWindow),
            Target::Button(RowId::HiveReopens) => self.toggle_listing(HiveListing::Reopens),
            Target::Choice(RowId::HiveWindows, index) => {
                let window = draw::addable_windows(&self.model).get(index).map(|window| (window.window, window.process_id))?;
                self.model.editor.view.listing = None;
                act(HiveAction::AddWindow { id, window: window.0, process: window.1 })
            }
            Target::Choice(RowId::HiveReopensList, index) => {
                let (routine, _, _) = reopen_choices(&self.model).into_iter().nth(index)?;
                self.model.editor.view.listing = None;
                if routine == hive.rebuild {
                    return Some(SettingsOutcome::redraw(true));
                }
                act(HiveAction::Rebuild { id, routine })
            }
            Target::Button(RowId::HiveSaveArrangement) => act(HiveAction::SaveArrangement(id)),
            Target::Button(row @ RowId::HiveDelete) => {
                if row_reason(&self.model, row, self.catalog).is_some() {
                    return Some(SettingsOutcome::unchanged());
                }
                // The focus, and its ring, open on the safe answer.
                self.confirm = Some((row, Arming::begin(Instant::now(), false)));
                self.focus = Some(Target::ConfirmNo(row));
                self.focus_visible = true;
                SettingsOutcome::redraw(true)
            }
            Target::ConfirmYes(row @ RowId::HiveDelete) => {
                let armed = self
                    .confirm
                    .as_ref()
                    .is_some_and(|(confirming, arming)| *confirming == row && arming.is_armed(began));
                if !armed {
                    return Some(SettingsOutcome::unchanged());
                }
                self.confirm = None;
                act(HiveAction::Delete(id))
            }
            _ => return None,
        })
    }

    /// Open the hive editor's list `listing`, or close it.
    fn toggle_listing(&mut self, listing: HiveListing) -> SettingsOutcome {
        let view = &mut self.model.editor.view;
        view.listing = (view.listing != Some(listing)).then_some(listing);
        SettingsOutcome::redraw(true)
    }

    /// What the hive's name field, or a member's, holds when it takes the
    /// focus: a member's the name it was given.
    pub(in crate::ui) fn hive_field_text(&self, row: RowId) -> Option<String> {
        let hive = open_hive(&self.model);
        match row {
            RowId::HiveName => hive.map(|hive| hive.name.clone()),
            RowId::HiveMember(index) => Some(hive?.members.get(index)?.name.clone().unwrap_or_default()),
            _ => None,
        }
    }

    /// Open the name field of the member at `index`, its words all chosen.
    pub(in crate::ui) fn begin_member_rename(&mut self, index: usize) -> SettingsOutcome {
        let Some(member) = open_hive(&self.model).and_then(|hive| hive.members.get(index)) else {
            return SettingsOutcome::unchanged();
        };
        self.model.editor.view.renaming = Some(member.id.clone());
        self.begin_field(Some(RowId::HiveMember(index)))
    }

    /// Follow a fresh model: the open member name field moves with its
    /// member when the members reorder, and closes when it is gone.
    pub(in crate::ui) fn follow_member_rename(&mut self) {
        let Some(id) = self.model.editor.view.renaming.clone() else {
            return;
        };
        let place = open_hive(&self.model).and_then(|hive| hive.members.iter().position(|member| member.id == id));
        let Some(field) = self.field.as_mut().filter(|field| matches!(field.row, Some(RowId::HiveMember(_)))) else {
            self.model.editor.view.renaming = None;
            return;
        };
        match place {
            Some(index) => field.row = Some(RowId::HiveMember(index)),
            None => {
                self.field = None;
                self.model.editor.view.renaming = None;
            }
        }
    }

    /// F2 on a member's row: its name field opens.
    pub(in crate::ui) fn rename_focused_member(&mut self) -> SettingsOutcome {
        match self.focus {
            Some(Target::Line(RowId::HiveMember(index), _)) => self.begin_member_rename(index),
            _ => SettingsOutcome::unchanged(),
        }
    }

    /// The change the hive's name field, or a member's, makes with `text`:
    /// a hive's empty name changes nothing; a member's takes its name away.
    pub(in crate::ui) fn apply_hive_field(&mut self, row: RowId, text: &str) -> Option<Option<SettingsOutcome>> {
        if !matches!(row, RowId::HiveName | RowId::HiveMember(_)) {
            return None;
        }
        let renamed = match row {
            RowId::HiveMember(_) => self.model.editor.view.renaming.take(),
            _ => None,
        };
        let hive = open_hive(&self.model)?;
        let name = text.trim();
        let action = match row {
            RowId::HiveMember(_) => {
                // Written to the member the field was opened for, wherever it now
                // stands; gone, the field closes and nothing is written.
                let Some(member) = hive.members.iter().find(|member| Some(&member.id) == renamed.as_ref()) else {
                    return Some(None);
                };
                if member.name.as_deref().unwrap_or("") == name {
                    return Some(None);
                }
                HiveAction::RenameMember { id: hive.id.clone(), member: member.id.clone(), name: name.to_owned() }
            }
            _ if name.is_empty() || name == hive.name => return Some(None),
            _ => HiveAction::Rename { id: hive.id.clone(), name: name.to_owned() },
        };
        Some(Some(SettingsOutcome::action(SettingsAction::Hive(action))))
    }
}

/// A member row's Rename, by its place among the row's buttons.
pub(in crate::ui) const RENAME: usize = 2;
