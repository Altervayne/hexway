//! What a window button menu's rows do once chosen: each closes the surface
//! (handing the focus back, or giving it up to what the row opens), then runs
//! its action on the slot the menu was opened for. Any row without an action
//! of its own just closes the menu.

// -- Crate Imports --
use super::super::AppState;
use crate::app::status::WatchUntil;
use crate::app::windows::grouping::ListSlot;
use crate::app::windows::request_follow::ArrangeAct;
use crate::platform::{ForeignWindow, WindowHandle};
use crate::ui::MenuAction;

impl AppState {
    /// Run what a menu row asks on `slot`, the one the menu was opened for.
    pub(in crate::app::state) fn run_menu_action(
        &mut self,
        menu_action: MenuAction,
        bar: WindowHandle,
        slot: &ListSlot,
    ) {
        match menu_action {
            MenuAction::NewWindow => {
                self.close_flyout(false);
                self.launch_slot(slot, false, true);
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
            MenuAction::OpenFileLocation => {
                self.close_flyout(false);
                self.open_slot_location(slot);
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
