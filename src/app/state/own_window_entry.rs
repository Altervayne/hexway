//! The settings window in Hexway's own window list. The tracker leaves
//! Hexway's windows out by design, so the settings window joins the list as
//! a button of its own while it is open, on the bar of the screen it is on
//! (the main bar's when that screen has none), wearing the mark. A click goes
//! through the window buttons' click table as a button of one window: what
//! was in front is read at the press, so it minimizes the window that was in
//! front and brings it forward otherwise, and the second click of a
//! double-click does nothing. Its menu closes it. Minimize, restore and close
//! are posted, so their sizes are delivered.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use crate::app::windows::clicks::{
    ButtonState, ClickAct, ClickButton, ClickInput, PressActive, decide_click,
};
use crate::platform::{SystemCommand, WindowHandle, double_click_time};
use crate::ui::copy::{CLOSE_WINDOW, HEXWAY_SETTINGS};
use crate::ui::{FlyoutKind, FlyoutRow, MenuAction, WindowButtonHit, WindowFlyout, WindowSlot};

/// The settings window's button, apart from every app's.
pub(super) const SETTINGS_SLOT_KEY: u64 = 0x4845_5857_4159_5345;
/// The settings window as the click table names its one window.
const SETTINGS_WINDOW: isize = SETTINGS_SLOT_KEY as isize;

/// What a press on the settings button sees: the window in front or not.
pub(super) fn settings_press(in_front: bool) -> PressActive {
    let window = in_front.then_some(SETTINGS_WINDOW);
    PressActive::sample(false, window, window)
}

/// What a plain click on the settings button does, from what its press saw
/// and whether a click on it just acted.
pub(super) fn settings_click(press: PressActive, just_acted: bool) -> ClickAct {
    let button = ButtonState {
        windows: &[SETTINGS_WINDOW],
        starting: false,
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

/// A bar's buttons with the settings window's first: the overflow takes buttons
/// from the end, so the way back to Settings stays on the bar.
pub(super) fn own_first(
    own: impl Iterator<Item = WindowSlot>,
    others: impl Iterator<Item = WindowSlot>,
) -> Vec<WindowSlot> {
    own.chain(others).collect()
}

impl AppState {
    /// The settings window's button, and the screen of the bar it goes on,
    /// while the window is open.
    pub(super) fn settings_slot(&self, main: &str) -> Option<(String, WindowSlot)> {
        let instance = self.settings_app.instance.as_ref()?;
        let screen = instance
            .handle
            .monitor_device_name()
            .filter(|screen| {
                self.bars
                    .iter()
                    .any(|bar| bar.monitor_device_name.eq_ignore_ascii_case(screen))
            })
            .unwrap_or_else(|| main.to_owned());
        let slot = WindowSlot {
            key: SETTINGS_SLOT_KEY,
            icon: None,
            initial: 'H',
            label: self.catalog().text(HEXWAY_SETTINGS).to_owned(),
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
    }

    /// Whether the settings window is in front now, as a press samples it.
    pub(super) fn settings_press_now(&self) -> PressActive {
        let in_front = self
            .settings_app
            .instance
            .as_ref()
            .is_some_and(|instance| instance.handle.is_foreground());
        settings_press(in_front)
    }

    /// A plain click on the settings window's button, `press` being what
    /// its press saw.
    pub(super) fn on_settings_button_click(&mut self, press: PressActive) {
        let Some(instance) = &self.settings_app.instance else {
            return;
        };
        let handle = instance.handle;
        let now = Instant::now();
        let guard = &mut self.windows.guard;
        let just_acted = guard.holds(SETTINGS_SLOT_KEY, now, double_click_time());
        match settings_click(press, just_acted) {
            ClickAct::Minimize(_) => {
                guard.arm(SETTINGS_SLOT_KEY, now);
                handle.post_system_command(SystemCommand::Minimize);
            }
            ClickAct::Activate(_) => {
                guard.arm(SETTINGS_SLOT_KEY, now);
                handle.request_foreground();
                if handle.is_minimized() {
                    handle.post_system_command(SystemCommand::Restore);
                }
            }
            _ => {}
        }
    }

    /// The settings window's button's menu.
    pub(super) fn open_settings_button_menu(&mut self, bar: WindowHandle) {
        let rows = vec![FlyoutRow::Action {
            action: MenuAction::CloseWindow,
            label: self.catalog().text(CLOSE_WINDOW).to_owned(),
            note: None,
            separated: false,
            confirm: None,
        }];
        let style = self.settings.effective.look.start_style;
        let flyout = WindowFlyout::new(FlyoutKind::BarMenu, rows, style, None, self.catalog());
        self.flyout.anchor = None;
        self.open_flyout(bar, WindowButtonHit::Slot(SETTINGS_SLOT_KEY), flyout, None);
    }

    /// "Close window" on the settings window's button.
    pub(super) fn close_settings_from_its_button(&mut self) {
        self.close_flyout(false);
        if let Some(instance) = &self.settings_app.instance {
            instance.handle.post_system_command(SystemCommand::Close);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SETTINGS_SLOT_KEY, SETTINGS_WINDOW, own_first, settings_click, settings_press};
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
            own: key == SETTINGS_SLOT_KEY,
            face: None,
            badge: Default::default(),
        }
    }

    #[test]
    fn the_settings_button_comes_first_so_the_overflow_never_takes_it() {
        let others = (1..=20).map(slot);
        let listed = own_first(std::iter::once(slot(SETTINGS_SLOT_KEY)), others);
        assert_eq!(listed[0].key, SETTINGS_SLOT_KEY);
        assert_eq!(listed.len(), 21);
        let without = own_first(std::iter::empty(), (1..=3).map(slot));
        assert_eq!(
            without.iter().map(|slot| slot.key).collect::<Vec<_>>(),
            [1, 2, 3]
        );
    }

    #[test]
    fn its_button_minimizes_it_in_front_brings_it_forward_behind_and_ignores_a_second_click() {
        assert_eq!(
            settings_click(settings_press(true), false),
            ClickAct::Minimize(SETTINGS_WINDOW)
        );
        assert_eq!(
            settings_click(settings_press(false), false),
            ClickAct::Activate(SETTINGS_WINDOW)
        );
        assert_eq!(
            settings_click(settings_press(false), true),
            ClickAct::Nothing
        );
        assert_eq!(
            settings_click(settings_press(true), true),
            ClickAct::Nothing
        );
    }
}
