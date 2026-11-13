//! The settings window, the editor window and the colour history window in
//! Hexway's own window list.
//! The tracker leaves Hexway's windows out by design, so each joins the list
//! as a button of its own while it is open, on the bar of the screen it is
//! on (the main bar's when that screen has none), wearing the logo, first on
//! the bar so the overflow never takes it. A click goes through the window
//! buttons' click table as a button of one window (`own_window_keys`).
//! Its menu closes it. Minimize, restore and close are posted, so their
//! sizes are delivered.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::own_window_keys::{own_click, own_pane, own_press, pane_slot_key};
use super::settings_window::Pane;
use crate::app::windows::clicks::{ClickAct, PressActive};
use crate::platform::{SystemCommand, WindowHandle, double_click_time};
use crate::ui::copy::{CLOSE_WINDOW, HEXWAY_SETTINGS, MODULES_HISTORY_TITLE};
use crate::ui::settings_copy::HISTORY_TITLE;
use crate::ui::{CONVERTER_TITLE, FlyoutKind, FlyoutRow, MenuAction, WindowButtonHit, WindowFlyout, WindowSlot};

impl AppState {
    /// The buttons of the settings window and the editor window, each with
    /// the screen of the bar it goes on, while they are open.
    pub(super) fn own_slots(&self, main: &str) -> Vec<(String, WindowSlot)> {
        Pane::ALL
            .into_iter()
            .filter_map(|pane| {
                let key = pane_slot_key(pane);
                let instance = self.settings_app.pane(pane)?;
                let screen = instance
                    .handle
                    .monitor_device_name()
                    .filter(|screen| self.bars.iter().any(|bar| bar.monitor_device_name.eq_ignore_ascii_case(screen)))
                    .unwrap_or_else(|| main.to_owned());
                let label = match pane {
                    Pane::Settings => self.catalog().text(HEXWAY_SETTINGS).to_owned(),
                    Pane::Record => instance.view.window_title(),
                    Pane::ColourHistory => self.catalog().text(HISTORY_TITLE).to_owned(),
                    Pane::Converter => self.catalog().text(CONVERTER_TITLE).to_owned(),
                    Pane::ModulesHistory => self.catalog().text(MODULES_HISTORY_TITLE).to_owned(),
                };
                let slot = WindowSlot {
                    key,
                    icon: None,
                    initial: 'H',
                    label,
                    windows: 1,
                    active: instance.handle.is_foreground(),
                    attention: false,
                    watched: false,
                    hung: false,
                    starting: false,
                    children: Vec::new(),
                    hive: None,
                    hive_tab: None,
                    own: true,
                    face: None,
                    badge: Default::default(),
                };
                Some((screen, slot))
            })
            .collect()
    }

    /// Whether the own window with button `key` is in front now, as a press
    /// samples it.
    pub(super) fn own_press_now(&self, key: u64) -> PressActive {
        let in_front = own_pane(key)
            .and_then(|pane| self.settings_app.pane(pane))
            .is_some_and(|instance| instance.handle.is_foreground());
        own_press(key, in_front)
    }

    /// A plain click on an own window's button with `key`, `press` being
    /// what its press saw.
    pub(super) fn on_own_button_click(&mut self, key: u64, press: PressActive) {
        let Some(instance) = own_pane(key).and_then(|pane| self.settings_app.pane(pane)) else {
            return;
        };
        let handle = instance.handle;
        let now = Instant::now();
        let guard = &mut self.windows.guard;
        let just_acted = guard.holds(key, now, double_click_time());
        match own_click(key, press, just_acted) {
            ClickAct::Minimize(_) => {
                guard.arm(key, now);
                handle.post_system_command(SystemCommand::Minimize);
            }
            ClickAct::Activate(_) => {
                guard.arm(key, now);
                handle.request_foreground();
                if handle.is_minimized() {
                    handle.post_system_command(SystemCommand::Restore);
                }
            }
            _ => {}
        }
    }

    /// An own window's button's menu.
    pub(super) fn open_own_button_menu(&mut self, bar: WindowHandle, key: u64) {
        let rows = vec![FlyoutRow::Action {
            action: MenuAction::CloseWindow,
            label: self.catalog().text(CLOSE_WINDOW).to_owned(),
            note: None,
            separated: false,
            confirm: None,
            access: None,
        }];
        let style = self.settings.effective.look.start_style;
        let flyout = WindowFlyout::new(FlyoutKind::BarMenu, rows, style, None, self.catalog());
        self.flyout.anchor = None;
        self.open_flyout(bar, WindowButtonHit::Slot(key), flyout, None);
    }

    /// "Close window" on an own window's button with `key`.
    pub(super) fn close_own_from_its_button(&mut self, key: u64) {
        self.close_flyout(false);
        if let Some(instance) = own_pane(key).and_then(|pane| self.settings_app.pane(pane)) {
            instance.handle.post_system_command(SystemCommand::Close);
        }
    }
}
