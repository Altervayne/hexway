//! The account's changes. The name and the picture Start shows change as
//! steps of Start's history, named without a name, written only when the
//! value changed, never while `config.ini` fixes them; going back to the
//! Windows picture takes out the picture and its crop in one step. The
//! account picker's steps are kept apart, so its Ctrl+Z, Ctrl+Y and Esc walk
//! those alone, and Esc leaves them out of the history as if never made.

// -- Crate Imports --
use super::AppState;
use crate::app::account::{PickerSteps, alias_write, picture_operations};
use crate::config::{AccountPicture, Edit, EditLabel, EditSaid, SettingKey, StepDirection, plan_step};
use crate::ui::{AccountPickerEvent, Landing};

impl AppState {
    /// Show `alias` (or the Windows name, with `None`), as one step.
    pub(super) fn set_account_name(&mut self, alias: Option<String>) {
        if self.settings.effective.is_locked(SettingKey::AccountAlias) {
            return self.refresh_start_layout(Landing::default());
        }
        let written = self.settings.session.store().setting_text(SettingKey::AccountAlias);
        let Some(alias) = alias_write(alias, written) else {
            return;
        };
        let operation = Edit::AccountAlias(alias.clone().unwrap_or_default()).operation();
        let said = if alias.is_some() { EditSaid::NameChanged } else { EditSaid::BackToWindowsName };
        self.commit_start_step(vec![operation], None, EditLabel::ChangeNameShown, &[said], Landing::default());
    }

    /// Show `picture` (or the Windows picture, with `None`, its crop taken
    /// out with it), as one step. A pick in the account's picker says
    /// nothing in the footer, and counts as the picker's only once the
    /// history holds a step for it.
    pub(super) fn set_account_picture(&mut self, picture: Option<AccountPicture>, picked: bool) {
        if self.settings.effective.is_locked(SettingKey::AccountPicture) {
            return self.refresh_start_layout(Landing::default());
        }
        let operations = picture_operations(picture.as_ref());
        let words = match picture {
            Some(_) => EditSaid::PictureChanged,
            None => EditSaid::BackToWindowsPicture,
        };
        let said: &[EditSaid] = if picked { &[] } else { &[words] };
        let before = self.start_history.newest_serial();
        self.commit_start_step(operations, None, EditLabel::ChangePictureShown, said, Landing::default());
        let after = self.start_history.newest_serial();
        if let (true, Some(steps)) = (picked, self.account.picker.as_mut()) {
            steps.record(before, after);
        }
    }

    /// What the account's picker did, for the steps it made.
    pub(super) fn on_account_picker(&mut self, event: AccountPickerEvent) {
        let mut steps = self.account.picker.take().unwrap_or_default();
        match event {
            AccountPickerEvent::Opened => steps = PickerSteps::default(),
            AccountPickerEvent::Undo if steps.may_undo(&self.start_history) => {
                steps.undid();
                self.walk_start_history(true);
            }
            AccountPickerEvent::Redo if steps.may_redo(&self.start_history) => {
                self.walk_start_history(false);
                steps.redid(self.start_history.newest_serial());
            }
            AccountPickerEvent::Undo | AccountPickerEvent::Redo => {}
            AccountPickerEvent::Kept => return,
            AccountPickerEvent::Cancelled => return self.walk_picker_back(&mut steps),
        }
        self.account.picker = Some(steps);
    }

    /// Esc on the account's picker: its own steps walk back, and the history
    /// keeps none of them.
    fn walk_picker_back(&mut self, steps: &mut PickerSteps) {
        let mut walked = Vec::new();
        for step in steps.take_all(&mut self.start_history) {
            let plan = plan_step(&step, self.settings.session.store(), StepDirection::Undo);
            if plan.operations.is_empty() {
                continue;
            }
            match self.settings.session.commit_operations(&plan.operations, None) {
                Ok(committed) => self.hand_to_writer(committed),
                Err(refused) => eprintln!("hexway: the picture was not put back: {refused}"),
            }
            walked.extend(plan.operations);
        }
        self.resolve_if_settings(&walked);
        self.refresh_start_layout(Landing::default());
    }
}
