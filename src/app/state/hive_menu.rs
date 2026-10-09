//! Hives in the menus. A hive's own menu brings it forward in its mode or the
//! other, puts windows back, saves where its windows stand, opens the naming
//! popover, and deletes it; a row that cannot act says why. A window's menu
//! makes a hive of that window, opens the capture panel, and adds the
//! window to a hive or takes it out of one. What each row does is here too.

// -- Crate Imports --
use super::AppState;
use super::hive_state::{expanded_path, hive_key};
use crate::app::windows::grouping::ListSlot;
use crate::config::{HiveMode, StepRun};
use crate::platform::WindowHandle;
use crate::ui::{FlyoutKind, FlyoutRow, MenuAction, WindowButtonHit, WindowFlyout};

/// The most hives a window's menu offers to add it to.
const MOST_HIVES_LISTED: usize = 6;

impl AppState {
    /// Open the menu of the hive whose button has `key`.
    pub(super) fn open_hive_menu(&mut self, bar: WindowHandle, key: u64, active: Option<isize>) {
        let Some(hive) = self.hive_of_key(key) else {
            return;
        };
        let other = match hive.mode_or(self.settings.effective.hives.default_mode) {
            HiveMode::OnlyThis => "Bring forward and keep others open (Shift+click)",
            HiveMode::OnTop => "Bring forward and minimize others (Shift+click)",
        };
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
            .map(|routine| format!("Used by {}", routine.name));
        let rows = vec![
            action(MenuAction::BringForward, "Bring forward", None, false),
            action(MenuAction::BringForwardOther, other, None, false),
            action(
                MenuAction::PutBack,
                "Put windows back",
                self.hives
                    .put_back
                    .is_empty()
                    .then(|| "Nothing to put back".to_owned()),
                true,
            ),
            action(
                MenuAction::SaveArrangement,
                "Save arrangement",
                (open == 0).then(|| "None of its windows is open".to_owned()),
                false,
            ),
            action(MenuAction::EditHive, "Edit hive...", None, true),
            action(MenuAction::DeleteHive, "Delete hive", used_by, false),
        ];
        let style = self.settings.effective.look.start_style;
        let flyout = WindowFlyout::new(FlyoutKind::Menu, rows, style, None);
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
        let note = refused.then(|| "Runs as administrator: Hexway cannot move it".to_owned());
        let mut rows = vec![
            action(
                MenuAction::NewHiveFromWindow,
                "New hive from this window",
                note.clone(),
                true,
            ),
            action(
                MenuAction::NewHiveFromOpen,
                "New hive from open windows...",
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
            rows.push(if holds {
                action(
                    MenuAction::RemoveFromHive {
                        hive: key,
                        window: bits,
                        process,
                    },
                    &format!("Remove from {}", hive.shown_name()),
                    None,
                    false,
                )
            } else {
                action(
                    MenuAction::AddToHive {
                        hive: key,
                        window: bits,
                        process,
                    },
                    &format!("Add to {}", hive.shown_name()),
                    note.clone(),
                    false,
                )
            });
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
            MenuAction::OpenMember(member) => {
                self.close_flyout(false);
                if let Some(hive) = hive {
                    self.open_member_app(&hive, member);
                }
            }
            MenuAction::CreateHive => self.create_hive_from_panel(bar),
            MenuAction::Done => self.finish_naming(),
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
