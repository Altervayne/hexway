//! The bar's own menu: a right-click on empty bar space or a status element
//! opens it where the pointer is, with the element's own
//! entries first, then Task Manager, Hexway's settings, Move bar where the
//! bar's edge is the person's to change, and a hive of every window on the
//! bar's screen. It shows no window, so a window coming or going leaves it
//! open.

// -- Crate Imports --
use super::AppState;
use super::own_window_keys::own_window;
use super::settings_lifecycle::SettingsOpening;
use crate::app::windows::menu_capture::MenuCapture;
use crate::platform::{LaunchRequest, WindowHandle};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::copy::{HEXWAY_SETTINGS, HIVE_ALL_ON_SCREEN, MOVE_BAR, TASK_MANAGER};
use crate::ui::{FlyoutKind, FlyoutRow, MenuAction, ModuleKind, WindowButtonHit, WindowFlyout};

/// What the bar's menu opens for: no button, so the overflow tile and every
/// window button still answer as themselves while it is open.
const BAR_MENU_KEY: u64 = 0x4845_5857_4159_4D4E;
const BAR_MENU_HIT: WindowButtonHit = WindowButtonHit::Slot(BAR_MENU_KEY);

/// The key of the own window's button `hit` names, when it names one.
fn own_key(hit: WindowButtonHit) -> Option<u64> {
    match hit {
        WindowButtonHit::Slot(key) => own_window(key).map(|_| key),
        _ => None,
    }
}

impl AppState {
    /// Open the bar's menu on `bar` at `at`, in the bar's DIPs, its status
    /// element's entries first when it opened over one.
    pub(super) fn open_bar_menu(&mut self, bar: WindowHandle, at: LogicalPoint, status: Option<ModuleKind>) {
        let catalog = self.catalog();
        let row = |action, label: &str, separated| FlyoutRow::Action {
            action,
            label: label.to_owned(),
            note: None,
            separated,
            confirm: None,
            access: None,
        };
        let mut rows = self.status_menu_rows(bar, status);
        rows.extend([
            // A line parts it from a status element's rows; first, it has none.
            row(MenuAction::OpenTaskManager, catalog.text(TASK_MANAGER), true),
            row(MenuAction::OpenHexwaySettings, catalog.text(HEXWAY_SETTINGS), true),
        ]);
        if self.can_move_bar(bar) {
            rows.push(row(MenuAction::MoveBar, catalog.text(MOVE_BAR), false));
        }
        rows.push(row(MenuAction::HiveAllOnScreen, catalog.text(HIVE_ALL_ON_SCREEN), true));
        let style = self.settings.effective.look.start_style;
        let flyout = WindowFlyout::new(FlyoutKind::BarMenu, rows, style, None, self.catalog());
        self.flyout.captured = MenuCapture::default();
        self.flyout.anchor = Some(LogicalRect {
            left: at.x,
            top: at.y,
            right: at.x,
            bottom: at.y,
        });
        self.open_flyout(bar, BAR_MENU_HIT, flyout, None);
    }

    /// Run a choice from the bar's menu, or from the settings window's
    /// button's. Returns whether it was one.
    pub(super) fn run_bar_menu_choice(
        &mut self,
        choice: MenuAction,
        bar: WindowHandle,
        hit: WindowButtonHit,
    ) -> bool {
        match choice {
            MenuAction::CloseWindow if own_key(hit).is_some() => {
                if let Some(key) = own_key(hit) {
                    self.close_own_from_its_button(key);
                }
            }
            MenuAction::OpenTaskManager => {
                self.close_flyout(false);
                self.request_launch("Task Manager", LaunchRequest::open(super::actions::TASK_MANAGER));
            }
            MenuAction::OpenHexwaySettings => {
                self.close_flyout(false);
                self.open_settings(SettingsOpening::FromBar(bar));
            }
            MenuAction::MoveBar => {
                self.close_flyout(false);
                self.start_moving_bar(bar);
            }
            MenuAction::HiveAllOnScreen => {
                self.close_flyout(false);
                self.hive_all_on_screen(bar);
            }
            MenuAction::QuietChoices
            | MenuAction::QuietFor(_)
            | MenuAction::QuietOff
            | MenuAction::FocusChoices
            | MenuAction::FocusFor(_)
            | MenuAction::FocusEnd
            | MenuAction::NotificationSettings
            | MenuAction::LevelBack => return self.run_quiet_menu_choice(choice),
            MenuAction::TrayShowOnBar | MenuAction::TrayMoveHidden | MenuAction::TrayUseDefault | MenuAction::TraySettings => {
                return self.run_tray_menu_choice(choice);
            }
            MenuAction::AnswerRun(_) | MenuAction::EditRunRoutine => {
                return self.run_chip_menu_choice(choice, bar);
            }
            MenuAction::NetworkSettings
            | MenuAction::SoundSettings
            | MenuAction::LanguageSettings
            | MenuAction::PowerSettings
            | MenuAction::VolumeMixer
            | MenuAction::GoToPlayer
            | MenuAction::HidePlayer => {
                self.close_flyout(false);
                self.run_status_menu_choice(choice, bar);
            }
            _ => return false,
        }
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BAR_MENU_HIT, own_key};
    use crate::app::state::own_window_keys::{RECORD_SLOT_KEY, SETTINGS_SLOT_KEY};
    use crate::ui::WindowButtonHit;

    #[test]
    fn the_bar_menu_is_opened_for_no_real_button() {
        assert_ne!(BAR_MENU_HIT, WindowButtonHit::Overflow);
        assert_eq!(own_key(BAR_MENU_HIT), None);
        assert_eq!(own_key(WindowButtonHit::Slot(SETTINGS_SLOT_KEY)), Some(SETTINGS_SLOT_KEY));
        assert_eq!(own_key(WindowButtonHit::Slot(RECORD_SLOT_KEY)), Some(RECORD_SLOT_KEY));
    }
}
