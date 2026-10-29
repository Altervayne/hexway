//! What the window list surface's choices do, and the open surface following
//! what it shows (`refresh_of` decides how). Choosing a window activates it
//! first, then the surface hides; a window closed from a row asks it to close
//! and the picker drops its row once it has gone; a menu's close rows close
//! the windows the menu showed, and only those still alive; a menu whose
//! windows changed, or a surface whose bar is gone, closes.

// -- Crate Imports --
use super::AppState;
use crate::app::status::WatchUntil;
use crate::app::windows::flyout_refresh::{Refresh, SlotState, refresh_of, still_open_rows};
use crate::app::windows::grouping::ListSlot;
use crate::app::windows::request_follow::ArrangeAct;
use crate::platform::{ForeignWindow, WindowHandle};
use crate::ui::{FlyoutChoice, FlyoutKind, MenuAction, WindowButtonHit, WindowFlyout};

impl AppState {
    /// The open surface follows what it shows: the picker drops a window
    /// that closed and moves its mark on, closing with the last one (a
    /// member's pick also with its hive); the overflow list follows the bar;
    /// a menu closes when its app's windows are no longer the ones it showed;
    /// a pin's tip stays until the pin has a window; any surface closes with
    /// its bar.
    pub(super) fn refresh_open_flyout(&mut self) {
        let (Some((bar, hit)), true) = (self.flyout.opened_for, self.flyout.visible) else {
            return;
        };
        if !self.bars.iter().any(|instance| instance.handle == bar) {
            self.close_flyout(true);
            return;
        }
        let Some(flyout) = self.flyout.flyout.as_ref() else {
            return;
        };
        let picking = flyout.picking();
        let refresh = refresh_of(flyout.kind(), hit, (flyout.slot(), picking.is_some()), |key| {
            let hive = self.hive_of_key(key).map(|_| SlotState {
                windows: 0,
                pinned: false,
            });
            self.slot_on(bar, key)
                .map(|slot| SlotState {
                    windows: slot.windows.len(),
                    pinned: slot.pin.is_some(),
                })
                .or(hive)
        });
        let rows = match refresh {
            Refresh::PickerRows(key) => match self.slot_on(bar, key) {
                Some(slot) => self.picker_rows(bar, &slot),
                None => Vec::new(),
            },
            Refresh::PickRows => {
                if picking.is_some_and(|(hive, _)| self.hive_named(hive).is_none()) {
                    self.close_flyout(true);
                    return;
                }
                let model = &self.windows.model;
                match still_open_rows(flyout.rows(), |bits| model.entry(bits).is_some()) {
                    Some(rows) => rows,
                    None => return,
                }
            }
            Refresh::OverflowRows => self.overflow_rows(bar),
            Refresh::CheckMenu(key) => {
                let now: Vec<ForeignWindow> = self
                    .slot_on(bar, key)
                    .map(|slot| slot.windows)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|bits| self.windows.model.entry(*bits))
                    .map(|entry| entry.window())
                    .collect();
                if !self.flyout.captured.still_shows(&now) {
                    self.close_flyout(true);
                }
                return;
            }
            Refresh::CardRows(key) => {
                let Some(hive) = self.hive_of_key(key) else {
                    self.close_flyout(true);
                    return;
                };
                let rows = self.hive_card_rows(&hive);
                if flyout.rows() == rows.as_slice() {
                    return;
                }
                rows
            }
            Refresh::Keep => return,
            Refresh::Close => Vec::new(),
        };
        if rows.is_empty() {
            self.close_flyout(true);
            return;
        }
        if let Some(flyout) = &mut self.flyout.flyout {
            flyout.set_rows(rows);
        }
        self.place_and_draw_flyout();
    }

    /// Run what the surface's choice asks.
    pub(super) fn on_flyout_choice(&mut self, choice: FlyoutChoice) {
        let Some((bar, hit)) = self.flyout.opened_for else {
            return;
        };
        let slot = match hit {
            WindowButtonHit::Slot(key)
            | WindowButtonHit::Child { slot: key, .. }
            | WindowButtonHit::NewWindow(key)
            | WindowButtonHit::Expand(key)
            | WindowButtonHit::ClosedMember { hive: key, .. } => self.slot_on(bar, key),
            WindowButtonHit::Overflow => None,
        };
        let picking = self.flyout.flyout.as_ref().and_then(|flyout| flyout.picking());
        let picking = picking.map(|(hive, member)| (hive.to_owned(), member.to_owned()));
        match choice {
            FlyoutChoice::Window(id) if picking.is_some() => {
                let (hive, member) = picking.unwrap_or_default();
                self.on_member_picked(&hive, &member, id as isize);
            }
            FlyoutChoice::Window(id) => {
                if self.shown_window(id).is_some() {
                    self.activate_window(id as isize, slot.as_ref().map(|slot| slot.key));
                }
                self.close_flyout(false);
            }
            FlyoutChoice::CloseWindow(id) => {
                if let Some(window) = self.shown_window(id) {
                    self.arrange(window, ArrangeAct::Close);
                }
            }
            FlyoutChoice::App(key) => {
                let return_to = self.flyout.return_to;
                let Some(slot) = self.slot_on(bar, key) else {
                    return;
                };
                match slot.windows.as_slice() {
                    [only] => {
                        self.activate_window(*only, Some(key));
                        self.close_flyout(false);
                    }
                    [] => {
                        self.close_flyout(false);
                        self.launch_from_slot(&slot, false);
                    }
                    _ => {
                        let rows = self.picker_rows(bar, &slot);
                        let style = self.settings.effective.look.start_style;
                        let flyout = WindowFlyout::new(
                            FlyoutKind::Picker,
                            rows,
                            style,
                            None,
                            self.catalog(),
                        )
                        .for_slot(key);
                        self.flyout.flyout = Some(flyout);
                        self.flyout.return_to = return_to;
                        self.place_and_draw_flyout();
                    }
                }
            }
            FlyoutChoice::ThumbButton { window, id, dismiss } => {
                if let Some(window) = self.shown_window(window) {
                    self.press_thumb_button(window, id);
                }
                if dismiss {
                    self.close_flyout(false);
                } else {
                    self.place_and_draw_flyout();
                }
            }
            FlyoutChoice::NewWindow(key) => {
                self.close_flyout(false);
                if let Some(slot) = self.slot_on(bar, key) {
                    self.launch_from_slot(&slot, false);
                }
            }
            FlyoutChoice::Action(menu_action) => {
                if self.run_hive_choice(menu_action, bar, hit)
                    || self.run_bar_menu_choice(menu_action, bar, hit)
                {
                    return;
                }
                let Some(slot) = slot else {
                    self.close_flyout(true);
                    return;
                };
                self.run_menu_action(menu_action, bar, &slot);
            }
        }
    }

    fn run_menu_action(&mut self, menu_action: MenuAction, bar: WindowHandle, slot: &ListSlot) {
        match menu_action {
            MenuAction::NewWindow => {
                self.close_flyout(false);
                self.launch_from_slot(slot, false);
            }
            MenuAction::PinToBar => {
                self.close_flyout(true);
                self.pin_slot(bar, slot);
            }
            MenuAction::UnpinFromBar => {
                self.close_flyout(true);
                self.unpin_slot(bar, slot);
            }
            MenuAction::UpdatePin => self.update_slot_pin(slot),
            MenuAction::PinToStart => {
                self.close_flyout(true);
                self.pin_slot_to_start(slot);
            }
            MenuAction::AppIcon => {
                self.close_flyout(false);
                self.pick_slot_app_icon(slot);
            }
            MenuAction::Watch => self.show_watch_choices(slot),
            MenuAction::WatchWindow(bits) => self.show_watch_window(slot, bits),
            MenuAction::WatchBack => self.watch_back(),
            MenuAction::WatchUntilCloses(bits) | MenuAction::WatchUntilTitle(bits) => {
                self.close_flyout(true);
                let until = if matches!(menu_action, MenuAction::WatchUntilCloses(_)) {
                    WatchUntil::Closes
                } else {
                    WatchUntil::TitleChanges
                };
                self.start_watch(slot, bits, until);
            }
            MenuAction::JumpItem(place) => self.run_jump_choice(place),
            MenuAction::JumpMore(index) => self.open_jump_more(index, self.flyout.submenu.by_keyboard),
            MenuAction::JumpRemove(place) => self.remove_jump_item(place),
            MenuAction::StopWatching(bits) => {
                self.close_flyout(true);
                self.stop_watch(bits);
            }
            MenuAction::CloseWindow | MenuAction::CloseAll => {
                let windows = self.flyout.captured.to_close(ForeignWindow::is_alive);
                self.close_flyout(true);
                for window in windows {
                    self.arrange(window, ArrangeAct::Close);
                }
            }
            _ => self.close_flyout(true),
        }
    }
}
