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
use super::{HiveAction, MODES, draw, open_hive, reopen_choices, row_reason};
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
