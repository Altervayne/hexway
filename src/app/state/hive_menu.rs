//! Hives in the menus. A hive's own menu brings it forward in its mode or the
//! other, puts windows back, saves where its windows stand, opens the naming
//! popover or the editor window, and deletes it after asking; a row that
//! cannot act says why. A window's hive rows are `window_hive_rows`; what
//! each row does is here.

// -- Crate Imports --
use super::AppState;
use super::hive_flyout_words::{
    BRING_FORWARD, BRING_FORWARD_KEEP, BRING_FORWARD_MINIMIZE, DELETE_HIVE, DELETE_QUESTION, EDIT_HIVE,
    NONE_OPEN, PUT_WINDOWS_BACK, RENAME_HIVE, SAVE_ARRANGEMENT, USED_BY,
};
use super::hive_words::NOTHING_TO_PUT_BACK;
use crate::config::{HiveMode, StepRun};
use crate::platform::WindowHandle;
use crate::ui::copy::{Phrase, routine_name};
use crate::ui::{FlyoutKind, FlyoutRow, MenuAction, WindowButtonHit, WindowFlyout};

impl AppState {
    /// Open the menu of the hive whose button has `key`.
    pub(super) fn open_hive_menu(&mut self, bar: WindowHandle, key: u64, active: Option<isize>) {
        let Some(hive) = self.hive_of_key(key) else {
            return;
        };
        let catalog = self.catalog();
        let text = |key| catalog.text(key);
        let other = text(
            match hive.mode_or(self.settings.effective.hives.default_mode) {
                HiveMode::OnlyThis => BRING_FORWARD_KEEP,
                HiveMode::OnTop => BRING_FORWARD_MINIMIZE,
            },
        );
        let open = self.open_members(&hive);
        let used_by = self
            .settings
            .session
            .store()
            .start()
            .routines()
            .iter()
            .find(|routine| {
                routine
                    .steps
                    .iter()
                    .any(|step| matches!(&step.run, StepRun::Hive(id) if *id == hive.id))
            })
            .map(|routine| catalog.fill(USED_BY, [&routine_name(&routine.name, catalog)]));
        let nothing_back = self.hives.put_back.is_empty().then(|| text(NOTHING_TO_PUT_BACK).to_owned());
        let none_open = (open == 0).then(|| text(NONE_OPEN).to_owned());
        // Delete asks first, so a stray click below Edit hive... deletes nothing.
        let delete = FlyoutRow::Action {
            action: MenuAction::DeleteHive,
            label: text(DELETE_HIVE).to_owned(),
            note: used_by,
            separated: true,
            confirm: Some(Phrase::new(DELETE_QUESTION)),
            access: None,
        };
        let rows = vec![
            action(MenuAction::BringForward, text(BRING_FORWARD), None, false),
            action(MenuAction::BringForwardOther, other, None, false),
            action(MenuAction::PutBack, text(PUT_WINDOWS_BACK), nothing_back, true),
            action(MenuAction::SaveArrangement, text(SAVE_ARRANGEMENT), none_open, false),
            action(MenuAction::RenameHive, text(RENAME_HIVE), None, true),
            action(MenuAction::EditHive, text(EDIT_HIVE), None, false),
            delete,
        ];
        let style = self.settings.effective.look.start_style;
        let flyout = WindowFlyout::new(FlyoutKind::Menu, rows, style, None, self.catalog());
        let return_to = active
            .and_then(|bits| self.windows.model.entry(bits))
            .map(|entry| entry.window());
        self.open_flyout(bar, WindowButtonHit::Slot(key), flyout, return_to);
    }

    /// Do what a hive row chose. Returns false for a row that is not one.
    pub(super) fn run_hive_choice(
        &mut self,
        choice: MenuAction,
        bar: WindowHandle,
        hit: WindowButtonHit,
    ) -> bool {
        let WindowButtonHit::Slot(key) = hit else {
            return false;
        };
        if let MenuAction::EditHiveOf(hive_key) = choice {
            if let Some(hive) = self.hive_of_key(hive_key) {
                self.edit_hive_in_window(bar, &hive);
            }
            return true;
        }
        let hive = self.hive_of_key(key);
        match choice {
            MenuAction::BringForward | MenuAction::BringForwardOther => {
                let Some(hive) = hive else {
                    return false;
                };
                self.close_flyout(false);
                let mode = hive.mode_or(self.settings.effective.hives.default_mode);
                let mode = if choice == MenuAction::BringForwardOther {
                    mode.other()
                } else {
                    mode
                };
                self.hives.guard.arm(key, std::time::Instant::now());
                self.bring_hive_forward_from(Some(bar), &hive, mode);
            }
            MenuAction::PutBack => {
                self.close_flyout(false);
                self.put_windows_back();
            }
            MenuAction::SaveArrangement => {
                self.close_flyout(true);
                if let Some(hive) = hive {
                    self.save_hive_arrangement(&hive);
                }
            }
            MenuAction::EditHive => {
                let Some(hive) = hive else {
                    return false;
                };
                // From the naming popover, what it shows is kept first.
                if self.flyout.flyout.as_ref().is_some_and(|flyout| flyout.hive().is_some()) {
                    self.finish_naming();
                }
                self.edit_hive_in_window(bar, &hive);
            }
            MenuAction::RenameHive => {
                let Some(hive) = hive else {
                    return false;
                };
                self.close_flyout(false);
                self.open_naming_popover(bar, &hive, false);
            }
            MenuAction::DeleteHive => {
                self.close_flyout(true);
                if let Some(hive) = hive {
                    self.delete_hive_record(&hive);
                }
            }
            MenuAction::NewHiveFromWindow => {
                let slot = self.slot_on(bar, key);
                self.close_flyout(true);
                if let Some(bits) = slot.and_then(|slot| self.slot_window(&slot)) {
                    self.new_hive_from_window(bar, bits);
                }
            }
            MenuAction::NewHiveFromOpen => {
                let right_clicked = self
                    .slot_on(bar, key)
                    .and_then(|slot| self.slot_window(&slot));
                let return_to = self.flyout.return_to;
                self.open_capture_panel(bar, hit, right_clicked, return_to);
            }
            MenuAction::AddToHive { .. } | MenuAction::RemoveFromHive { .. } => {
                self.close_flyout(true);
                self.change_membership(choice);
            }
            MenuAction::NameInHive { hive, window, process } => self.name_in_hive(bar, (hive, window, process)),
            MenuAction::PickMember(member) => self.pick_member_window(bar, key, member),
            MenuAction::OpenMember(member) => {
                self.close_flyout(false);
                if let Some(hive) = hive {
                    self.open_member_app(&hive, member);
                }
            }
            MenuAction::CreateHive => self.create_hive_from_panel(bar),
            MenuAction::Done => self.finish_naming(),
            MenuAction::HiveIcon => {
                let id = self.flyout.flyout.as_ref().and_then(|flyout| flyout.hive().map(str::to_owned));
                self.finish_naming();
                if let Some(id) = id {
                    self.pick_hive_icon(&id);
                }
            }
            MenuAction::Cancel => self.close_flyout(true),
            _ => return false,
        }
        true
    }
}

/// A menu row.
pub(super) fn action(action: MenuAction, label: &str, note: Option<String>, separated: bool) -> FlyoutRow {
    FlyoutRow::Action {
        action,
        label: label.to_owned(),
        note,
        separated,
        confirm: None,
        access: None,
    }
}
