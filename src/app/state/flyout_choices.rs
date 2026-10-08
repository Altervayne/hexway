//! What the window list surface's choices do, and the open surface following
//! what it shows. Choosing a window activates it first, then the surface
//! hides; a window closed from a row asks it to close and the picker drops its
//! row once it has gone; a menu's close rows close the windows the menu
//! showed, and only those still alive; a menu whose windows changed, or a
//! surface whose bar is gone, closes.

// -- Crate Imports --
use super::AppState;
use crate::app::windows::grouping::ListSlot;
use crate::app::windows::request_follow::ArrangeAct;
use crate::platform::ForeignWindow;
use crate::ui::{FlyoutChoice, FlyoutKind, MenuAction, WindowButtonHit, WindowFlyout};

impl AppState {
    /// The open surface follows what it shows: the picker drops a window
    /// that closed and moves its mark on, closing with the last one; the
    /// overflow list follows the bar; a menu closes when its app's windows are
    /// no longer the ones it showed; any surface closes with its bar.
    pub(super) fn refresh_open_flyout(&mut self) {
        let (Some((bar, hit)), true) = (self.flyout.opened_for, self.flyout.visible) else {
            return;
        };
        if !self.bars.iter().any(|instance| instance.handle == bar) {
            self.close_flyout(true);
            return;
        }
        let Some(kind) = self.flyout.flyout.as_ref().map(WindowFlyout::kind) else {
            return;
        };
        let slot = match hit {
            WindowButtonHit::Slot(key) => self.slot_on(bar, key),
            WindowButtonHit::Overflow => None,
        };
        let rows = match (kind, slot) {
            (FlyoutKind::Picker, Some(slot)) if !slot.windows.is_empty() => {
                self.picker_rows(bar, &slot)
            }
            (FlyoutKind::Overflow, _) => self.overflow_rows(bar),
            (FlyoutKind::Menu, Some(slot)) => {
                let now: Vec<ForeignWindow> = slot
                    .windows
                    .iter()
                    .filter_map(|bits| self.windows.model.entry(*bits))
                    .map(|entry| entry.window())
                    .collect();
                if !self.flyout.captured.still_shows(&now) {
                    self.close_flyout(true);
                }
                return;
            }
            _ => Vec::new(),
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
            WindowButtonHit::Slot(key) => self.slot_on(bar, key),
            WindowButtonHit::Overflow => None,
        };
        match choice {
            FlyoutChoice::Window(id) => {
                self.activate_window(id as isize, slot.as_ref().map(|slot| slot.key));
                self.close_flyout(false);
            }
            FlyoutChoice::CloseWindow(id) => {
                if let Some(entry) = self.windows.model.entry(id as isize) {
                    let window = entry.window();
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
                        let flyout = WindowFlyout::new(FlyoutKind::Picker, rows, style, None);
                        self.flyout.flyout = Some(flyout);
                        self.flyout.return_to = return_to;
                        self.place_and_draw_flyout();
                    }
                }
            }
            FlyoutChoice::NewWindow(key) => {
                self.close_flyout(false);
                if let Some(slot) = self.slot_on(bar, key) {
                    self.launch_from_slot(&slot, false);
                }
            }
            FlyoutChoice::Action(menu_action) => {
                let Some(slot) = slot else {
                    self.close_flyout(true);
                    return;
                };
                self.run_menu_action(menu_action, &slot);
            }
        }
    }

    fn run_menu_action(&mut self, menu_action: MenuAction, slot: &ListSlot) {
        match menu_action {
            MenuAction::NewWindow => {
                self.close_flyout(false);
                self.launch_from_slot(slot, false);
            }
            MenuAction::PinToBar => {
                self.close_flyout(true);
                self.pin_slot(slot);
            }
            MenuAction::UnpinFromBar => {
                self.close_flyout(true);
                self.unpin_slot(slot);
            }
            MenuAction::CloseWindow | MenuAction::CloseAll => {
                let windows = self.flyout.captured.to_close(ForeignWindow::is_alive);
                self.close_flyout(true);
                for window in windows {
                    self.arrange(window, ArrangeAct::Close);
                }
            }
        }
    }
}
