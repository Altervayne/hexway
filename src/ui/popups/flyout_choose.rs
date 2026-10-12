//! Choosing a row of a window list surface: a window, an app, "New window"
//! or a menu action becomes the application's choice; a row that asks first
//! opens its inline confirm, which an input accepts only once it has armed;
//! a form's tick, colour or mode changes in place, and Enter in its name
//! field does what its own button does; a row that says why it cannot act
//! does nothing.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::flyout::{RowConfirm, WindowFlyout};
use super::flyout_events::{FlyoutChoice, FlyoutOutcome};
use super::menu_action::MenuAction;
use super::rows::FlyoutRow;
use crate::ui::start::Arming;

impl WindowFlyout {
    /// Choose the row at `index`: a confirming row opens its confirm first.
    pub(super) fn choose(
        &mut self,
        index: usize,
        on_close: bool,
        now: Instant,
        enter: bool,
    ) -> FlyoutOutcome {
        let mut outcome = FlyoutOutcome {
            redraw: true,
            ..FlyoutOutcome::default()
        };
        let Some(row) = self.rows.get(index) else {
            return FlyoutOutcome::default();
        };
        outcome.choice = match row {
            FlyoutRow::Window { id, .. } if on_close => Some(FlyoutChoice::CloseWindow(*id)),
            FlyoutRow::Window { id, .. } => Some(FlyoutChoice::Window(*id)),
            FlyoutRow::App { slot, .. } => Some(FlyoutChoice::App(*slot)),
            FlyoutRow::Tip { .. } => None,
            FlyoutRow::NewWindow { slot } => Some(FlyoutChoice::NewWindow(*slot)),
            FlyoutRow::Action { note: Some(_), .. } => None,
            FlyoutRow::Action {
                confirm: Some(question),
                ..
            } => {
                let arming = Arming::begin(now, enter);
                outcome.deadline = arming.arms_at();
                self.confirm = Some(RowConfirm {
                    row: index,
                    question: question.render(self.catalog),
                    arming,
                });
                None
            }
            FlyoutRow::Action { action, .. } => Some(FlyoutChoice::Action(*action)),
            FlyoutRow::Check { .. } | FlyoutRow::Swatches { .. } | FlyoutRow::Mode { .. } => {
                self.choose_form_row(index, None, None);
                None
            }
            FlyoutRow::Section { .. } => {
                self.toggle_section(index);
                None
            }
            // Enter in the name field does what the form's own button does.
            FlyoutRow::Name { .. } => self.rows.iter().find_map(|row| match row {
                FlyoutRow::Action {
                    action: action @ (MenuAction::CreateHive | MenuAction::Done),
                    note: None,
                    ..
                } => Some(FlyoutChoice::Action(*action)),
                _ => None,
            }),
            FlyoutRow::Heading { .. }
            | FlyoutRow::Note { .. }
            | FlyoutRow::Member { .. }
            | FlyoutRow::Miniature(_) => None,
        };
        outcome
    }

    /// Accept the open confirm when an input that began at `began` may.
    pub(super) fn accept_confirm(&mut self, began: Instant) -> FlyoutOutcome {
        let Some(confirm) = &self.confirm else {
            return FlyoutOutcome::default();
        };
        if !confirm.arming.is_armed(began) {
            return FlyoutOutcome::default();
        }
        let action = match self.rows.get(confirm.row) {
            Some(FlyoutRow::Action { action, .. }) => *action,
            _ => return FlyoutOutcome::default(),
        };
        self.confirm = None;
        FlyoutOutcome {
            redraw: true,
            choice: Some(FlyoutChoice::Action(action)),
            ..FlyoutOutcome::default()
        }
    }
}
