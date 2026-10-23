//! Hives in the menus. A hive's own menu brings it forward in its mode or the
//! other, puts windows back, saves where its windows stand, opens the naming
//! popover or the editor window, and deletes it after asking; a row that
//! cannot act says why. A window's menu makes a hive of it, opens the capture
//! panel, adds it to a hive or takes it out of one, and opens its hive's
//! editor. What each row does is here too.

// -- Crate Imports --
use super::AppState;
use super::hive_flyout_words::{
    ADD_TO, BRING_FORWARD, BRING_FORWARD_KEEP, BRING_FORWARD_MINIMIZE, CANNOT_MOVE, DELETE_HIVE,
    DELETE_QUESTION, EDIT_HIVE, EDIT_NAMED, FROM_OPEN_WINDOWS, FROM_THIS_WINDOW, NONE_OPEN,
    PUT_WINDOWS_BACK, REMOVE_FROM, RENAME_HIVE, SAVE_ARRANGEMENT, USED_BY,
};
use super::hive_state::{expanded_path, hive_key};
use super::hive_words::{NOTHING_TO_PUT_BACK, SUGGESTED_NAME};
use crate::app::windows::grouping::ListSlot;
use crate::config::{HiveMode, StepRun};
use crate::platform::WindowHandle;
use crate::ui::copy::{Phrase, routine_name};
use crate::ui::{FlyoutKind, FlyoutRow, MenuAction, WindowButtonHit, WindowFlyout};

/// The most hives a window's menu offers to add it to.
const MOST_HIVES_LISTED: usize = 6;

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

    /// The hive rows of a window's menu: make a hive of it or of the open
    /// windows, and add it to a hive or take it out of one.
    pub(super) fn hive_rows_for(&self, slot: &ListSlot) -> Vec<FlyoutRow> {
        let Some(window) = self
            .slot_window(slot)
            .and_then(|bits| self.windows.model.entry(bits))
            .map(|entry| entry.window())
        else {
            return Vec::new();
        };
        let (bits, process) = (window.bits(), window.process_id());
        let refused = self.windows.refused.contains(&window);
        let catalog = self.catalog();
        let note = refused.then(|| catalog.text(CANNOT_MOVE).to_owned());
        let mut rows = vec![
            action(
                MenuAction::NewHiveFromWindow,
                catalog.text(FROM_THIS_WINDOW),
                note.clone(),
                true,
            ),
            action(
                MenuAction::NewHiveFromOpen,
                catalog.text(FROM_OPEN_WINDOWS),
                None,
                false,
            ),
        ];
        let candidates = self.hive_candidates();
        let hives = self.settings.session.store().hives();
        for hive in hives.iter().take(MOST_HIVES_LISTED) {
            let bound = self
                .hives
                .bindings
                .tentative(hive, &candidates, &expanded_path);
            let holds = bound
                .iter()
                .any(|(_, at)| at.is_some_and(|at| candidates[at].window.bits() == bits));
            let key = hive_key(&hive.id);
            let name = hive.name_or(catalog.text(SUGGESTED_NAME));
            if holds {
                let remove = MenuAction::RemoveFromHive { hive: key, window: bits, process };
                rows.push(action(remove, &catalog.fill(REMOVE_FROM, [name]), None, false));
                // The way to the hive's editor, right under its own row.
                rows.push(action(MenuAction::EditHiveOf(key), &catalog.fill(EDIT_NAMED, [name]), None, false));
            } else {
                let add = MenuAction::AddToHive { hive: key, window: bits, process };
                rows.push(action(add, &catalog.fill(ADD_TO, [name]), note.clone(), false));
            }
        }
        rows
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
fn action(action: MenuAction, label: &str, note: Option<String>, separated: bool) -> FlyoutRow {
    FlyoutRow::Action {
        action,
        label: label.to_owned(),
        note,
        separated,
        confirm: None,
    }
}
