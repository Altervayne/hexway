//! The settings window, the editor window, the colour history window and
//! every Hexsnap editor in Hexway's own window list.
//! The tracker leaves Hexway's windows out by design, so each joins the list
//! as a button of its own while it is open, on the bar of the screen it is
//! on (the main bar's when that screen has none), drawing its logo (an
//! editor Hexsnap's, the colour history Hexpick's, the rest Hexway's; the
//! program's icon resource stays for Alt+Tab), where `own_places` puts it. A click goes through the window
//! buttons' click table as a button of one window (`own_window_keys`).
//! Its menu closes it. Minimize, restore and close are posted, so their
//! sizes are delivered.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::own_window_keys::{OwnWindow, own_click, own_press, own_window, pane_slot_key, snap_editor_slot_key};
use super::settings_window::Pane;
use crate::app::windows::clicks::{ClickAct, PressActive};
use crate::platform::{SystemCommand, WindowHandle, double_click_time};
use crate::ui::copy::{CLOSE_WINDOW, HEXWAY_SETTINGS, MODULES_HISTORY_TITLE, SNAP_EDITOR_TITLE};
use crate::ui::settings_copy::HISTORY_TITLE;
use crate::ui::{
    CONVERTER_TITLE, UPDATE_DETAILS_TITLE, FlyoutKind, FlyoutRow, MenuAction, ModuleLogo, WindowButtonHit, WindowFlyout, WindowSlot,
};

impl AppState {
    /// The buttons of the settings window, the editor window and every
    /// Hexsnap editor, each with the screen of the bar it goes on, while
    /// they are open. An editor refused the foreground asks for attention.
    pub(super) fn own_slots(&self, main: &str) -> Vec<(String, WindowSlot)> {
        let panes = Pane::ALL.into_iter().filter_map(|pane| {
            let instance = self.settings_app.pane(pane)?;
            let label = self.own_window_name(OwnWindow::Pane(pane));
            Some(self.own_slot(main, (pane_slot_key(pane), pane_logo(pane)), instance.handle, label, false))
        });
        let editors = self.snap_editors.buttons().map(|(serial, handle, attention)| {
            let key = (snap_editor_slot_key(serial), Some(ModuleLogo::Hexsnap));
            self.own_slot(main, key, handle, self.own_window_name(OwnWindow::SnapEditor(serial)), attention)
        });
        panes.chain(editors).collect()
    }

    /// The button of the own window with `key`, while it is open.
    pub(super) fn own_shown(&self, key: u64) -> Option<WindowSlot> {
        self.own_slots("").into_iter().map(|(_, slot)| slot).find(|slot| slot.key == key)
    }

    /// What `own` is called, on its button and on the top bar.
    pub(super) fn own_window_name(&self, own: OwnWindow) -> String {
        let title = match own {
            OwnWindow::Pane(Pane::Record) => {
                return self.settings_app.record.as_ref().map(|instance| instance.view.window_title()).unwrap_or_default();
            }
            OwnWindow::Pane(Pane::Settings) => HEXWAY_SETTINGS,
            OwnWindow::Pane(Pane::ColourHistory) => HISTORY_TITLE,
            OwnWindow::Pane(Pane::Converter) => CONVERTER_TITLE,
            OwnWindow::Pane(Pane::ModulesHistory) => MODULES_HISTORY_TITLE,
            OwnWindow::Pane(Pane::Update) => UPDATE_DETAILS_TITLE,
            OwnWindow::SnapEditor(_) => SNAP_EDITOR_TITLE,
        };
        self.catalog().text(title).to_owned()
    }

    /// Every own app window that is open, and its window.
    pub(super) fn own_app_windows(&self) -> impl Iterator<Item = (OwnWindow, WindowHandle)> + '_ {
        let panes = Pane::ALL.into_iter().filter_map(|pane| Some((OwnWindow::Pane(pane), self.settings_app.pane(pane)?.handle)));
        panes.chain(self.snap_editors.buttons().map(|(serial, handle, _)| (OwnWindow::SnapEditor(serial), handle)))
    }

    /// The button of the own window `handle` with `key`, drawing `logo` (a
    /// module's, or Hexway's with none), and the screen of the bar it goes on.
    fn own_slot(
        &self,
        main: &str,
        (key, own_logo): (u64, Option<ModuleLogo>),
        handle: WindowHandle,
        label: String,
        attention: bool,
    ) -> (String, WindowSlot) {
        let screen = handle
            .monitor_device_name()
            .filter(|screen| self.bars.iter().any(|bar| bar.monitor_device_name.eq_ignore_ascii_case(screen)))
            .unwrap_or_else(|| main.to_owned());
        let slot = WindowSlot {
            key,
            icon: None,
            initial: 'H',
            label,
            windows: 1,
            active: handle.is_foreground(),
            front: handle.is_foreground(),
            pinned: false,
            attention,
            watched: false,
            hung: false,
            starting: false,
            children: Vec::new(),
            hive: None,
            hive_tab: None,
            own: true,
            own_logo,
            face: None,
            badge: Default::default(),
        };
        (screen, slot)
    }

    /// The window of the own button with `key`, while it is open.
    fn own_handle(&self, key: u64) -> Option<WindowHandle> {
        let own = own_window(key)?;
        self.own_app_windows().find(|(open, _)| *open == own).map(|(_, handle)| handle)
    }

    /// Whether the own window with button `key` is in front now, as a press
    /// samples it.
    pub(super) fn own_press_now(&self, key: u64) -> PressActive {
        let in_front = self.own_handle(key).is_some_and(WindowHandle::is_foreground);
        own_press(key, in_front)
    }

    /// A plain click on an own window's button with `key`, `press` being
    /// what its press saw.
    pub(super) fn on_own_button_click(&mut self, key: u64, press: PressActive) {
        let Some(handle) = self.own_handle(key) else {
            return;
        };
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
        if let Some(handle) = self.own_handle(key) {
            handle.post_system_command(SystemCommand::Close);
        }
    }
}

/// The logo `pane`'s button draws: the colour history's is Hexpick's, every
/// other pane's Hexway's.
fn pane_logo(pane: Pane) -> Option<ModuleLogo> {
    match pane {
        Pane::ColourHistory => Some(ModuleLogo::Hexpick),
        Pane::Settings | Pane::Record | Pane::Converter | Pane::ModulesHistory | Pane::Update => None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::pane_logo;
    use crate::app::state::settings_window::Pane;
    use crate::ui::ModuleLogo;

    #[test]
    fn each_pane_button_draws_its_logo() {
        assert_eq!(pane_logo(Pane::ColourHistory), Some(ModuleLogo::Hexpick));
        for pane in [Pane::Settings, Pane::Record, Pane::Converter, Pane::ModulesHistory, Pane::Update] {
            assert_eq!(pane_logo(pane), None, "{pane:?}: Hexway's own");
        }
    }
}
