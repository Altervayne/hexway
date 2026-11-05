//! The settings window, the editor window and the colour history window in
//! Hexway's own window list.
//! The tracker leaves Hexway's windows out by design, so each joins the list
//! as a button of its own while it is open, on the bar of the screen it is
//! on (the main bar's when that screen has none), wearing the logo, first on
//! the bar so the overflow never takes it. A click goes through the window
//! buttons' click table as a button of one window: what was in front is read
//! at the press, so it minimizes the window that was in front and brings it
//! forward otherwise, and the second click of a double-click does nothing.
//! Its menu closes it. Minimize, restore and close are posted, so their
//! sizes are delivered.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::settings_window::Pane;
use crate::app::windows::clicks::{
    ButtonState, ClickAct, ClickButton, ClickInput, PressActive, decide_click,
};
use crate::platform::{SystemCommand, WindowHandle, double_click_time};
use crate::ui::copy::{CLOSE_WINDOW, HEXWAY_SETTINGS};
use crate::ui::settings_copy::HISTORY_TITLE;
use crate::ui::{CONVERTER_TITLE, FlyoutKind, FlyoutRow, MenuAction, WindowButtonHit, WindowFlyout, WindowSlot};

/// The settings window's button and the editor window's, apart from every
/// app's.
pub(super) const SETTINGS_SLOT_KEY: u64 = 0x4845_5857_4159_5345;
pub(super) const RECORD_SLOT_KEY: u64 = 0x4845_5857_4159_4544;
pub(super) const HISTORY_SLOT_KEY: u64 = 0x4845_5857_4159_4849;
pub(super) const CONVERTER_SLOT_KEY: u64 = 0x4845_5857_4159_434F;

/// The window whose button has `key`, when it is one of Hexway's own.
pub(super) fn own_pane(key: u64) -> Option<Pane> {
    match key {
        SETTINGS_SLOT_KEY => Some(Pane::Settings),
        RECORD_SLOT_KEY => Some(Pane::Record),
        HISTORY_SLOT_KEY => Some(Pane::History),
        CONVERTER_SLOT_KEY => Some(Pane::Converter),
        _ => None,
    }
}

/// What a press on an own window's button with `key` sees: the window in
/// front or not.
pub(super) fn own_press(key: u64, in_front: bool) -> PressActive {
    let window = in_front.then_some(key as isize);
    PressActive::sample(false, window, window)
}

/// What a plain click on an own window's button with `key` does, from what
/// its press saw and whether a click on it just acted.
pub(super) fn own_click(key: u64, press: PressActive, just_acted: bool) -> ClickAct {
    let windows = [key as isize];
    let button = ButtonState {
        windows: &windows,
        just_launched: false,
        just_activated: just_acted,
        picker_open: false,
    };
    let input = ClickInput {
        button: ClickButton::Primary,
        control: false,
        shift: false,
    };
    decide_click(button, press, input).act
}

/// A bar's buttons with Hexway's own windows' first: the overflow takes
/// buttons from the end, so the way back to them stays on the bar.
pub(super) fn own_first(
    own: impl Iterator<Item = WindowSlot>,
    others: impl Iterator<Item = WindowSlot>,
) -> Vec<WindowSlot> {
    own.chain(others).collect()
}

impl AppState {
    /// The buttons of the settings window and the editor window, each with
    /// the screen of the bar it goes on, while they are open.
    pub(super) fn own_slots(&self, main: &str) -> Vec<(String, WindowSlot)> {
        let panes = [
            (Pane::Settings, SETTINGS_SLOT_KEY),
            (Pane::Record, RECORD_SLOT_KEY),
            (Pane::History, HISTORY_SLOT_KEY),
            (Pane::Converter, CONVERTER_SLOT_KEY),
        ];
        panes
            .into_iter()
            .filter_map(|(pane, key)| {
                let instance = self.settings_app.pane(pane)?;
                let screen = instance
                    .handle
                    .monitor_device_name()
                    .filter(|screen| self.bars.iter().any(|bar| bar.monitor_device_name.eq_ignore_ascii_case(screen)))
                    .unwrap_or_else(|| main.to_owned());
                let label = match pane {
                    Pane::Settings => self.catalog().text(HEXWAY_SETTINGS).to_owned(),
                    Pane::Record => instance.view.window_title(),
                    Pane::History => self.catalog().text(HISTORY_TITLE).to_owned(),
                    Pane::Converter => self.catalog().text(CONVERTER_TITLE).to_owned(),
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        CONVERTER_SLOT_KEY, HISTORY_SLOT_KEY, RECORD_SLOT_KEY, SETTINGS_SLOT_KEY, own_click, own_first, own_pane, own_press,
    };
    use crate::app::state::settings_window::Pane;
    use crate::app::windows::clicks::ClickAct;
    use crate::ui::WindowSlot;

    fn slot(key: u64) -> WindowSlot {
        WindowSlot {
            key,
            icon: None,
            initial: 'A',
            label: String::new(),
            windows: 1,
            active: false,
            attention: false,
            watched: false,
            hung: false,
            starting: false,
            children: Vec::new(),
            hive: None,
            hive_tab: None,
            own: own_pane(key).is_some(),
            face: None,
            badge: Default::default(),
        }
    }

    #[test]
    fn the_own_buttons_come_first_so_the_overflow_never_takes_them() {
        let others = (1..=20).map(slot);
        let own = [slot(SETTINGS_SLOT_KEY), slot(RECORD_SLOT_KEY)];
        let listed = own_first(own.into_iter(), others);
        assert_eq!((listed[0].key, listed[1].key), (SETTINGS_SLOT_KEY, RECORD_SLOT_KEY));
        assert_eq!(listed.len(), 22);
        let without = own_first(std::iter::empty(), (1..=3).map(slot));
        assert_eq!(
            without.iter().map(|slot| slot.key).collect::<Vec<_>>(),
            [1, 2, 3]
        );
    }

    #[test]
    fn each_own_button_minimizes_its_window_in_front_brings_it_forward_behind_and_ignores_a_second_click() {
        for key in [SETTINGS_SLOT_KEY, RECORD_SLOT_KEY, HISTORY_SLOT_KEY, CONVERTER_SLOT_KEY] {
            let window = key as isize;
            assert_eq!(own_click(key, own_press(key, true), false), ClickAct::Minimize(window));
            assert_eq!(own_click(key, own_press(key, false), false), ClickAct::Activate(window));
            assert_eq!(own_click(key, own_press(key, false), true), ClickAct::Nothing);
            assert_eq!(own_click(key, own_press(key, true), true), ClickAct::Nothing);
        }
        assert_eq!(own_pane(RECORD_SLOT_KEY), Some(Pane::Record));
        assert_eq!(own_pane(HISTORY_SLOT_KEY), Some(Pane::History));
        assert_eq!(own_pane(CONVERTER_SLOT_KEY), Some(Pane::Converter));
        assert_eq!(own_pane(7), None);
    }
}
