//! What follows a row's activation: a screen row's change handed back or
//! refused under its row, the inline confirm accepted, and a change handed
//! back as one step.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::outcome::{SettingsAction, SettingsOutcome, StepRow};
use super::rows::RowId;
use crate::config::Edit;
use crate::ui::copy::Phrase;

impl SettingsView {
    /// A screen row's change handed back, or its refusal said under the row.
    pub(super) fn screen_change(
        &mut self,
        row: RowId,
        change: Option<Result<SettingsAction, Phrase>>,
    ) -> SettingsOutcome {
        match change {
            Some(Ok(action)) => {
                self.note = None;
                SettingsOutcome::action(action)
            }
            Some(Err(reason)) => {
                self.note = Some((row, reason));
                SettingsOutcome::redraw(true)
            }
            None => SettingsOutcome::redraw(true),
        }
    }

    /// The confirm on `row` accepted, when it was armed for an input that
    /// began at `began`.
    pub(super) fn accept_confirm(&mut self, row: RowId, began: Instant) -> SettingsOutcome {
        let armed = self
            .confirm
            .as_ref()
            .is_some_and(|(confirming, arming)| *confirming == row && arming.is_armed(began));
        if !armed {
            return SettingsOutcome::unchanged();
        }
        self.confirm = None;
        let action = match row {
            RowId::ResetPage(page) => SettingsAction::ResetPage(page),
            RowId::ResetAll => SettingsAction::ResetAll,
            RowId::Quit => SettingsAction::Quit,
            RowId::Handover => SettingsAction::Handover,
            RowId::ImportConfirm => SettingsAction::ConfirmImport,
            _ => return SettingsOutcome::redraw(true),
        };
        SettingsOutcome::action(action)
    }

    /// Hand back `edits` as one change named `label`; a second change from the
    /// `coalesce` row within a moment joins it.
    pub(in crate::ui) fn commit_edits(
        &mut self,
        (edits, label): (Vec<Edit>, Phrase),
        coalesce: Option<RowId>,
    ) -> SettingsOutcome {
        SettingsOutcome::action(SettingsAction::Commit {
            label,
            edits,
            coalesce: coalesce.map(StepRow),
            announce: false,
        })
    }
}
