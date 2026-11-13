//! The context menu in the history window's state: which entry it is open
//! on, where, and the item the keys are on; the acts it and the detail
//! sheet's buttons may run, asked of the entry as the list holds it now.

// -- Crate Imports --
use super::menu::{Acts, Menu};
use super::state::HistoryWindowState;
use crate::render::LogicalPoint;
use crate::ui::status::{RowAct, RowAction};

impl HistoryWindowState {
    pub(in crate::ui) fn menu(&self) -> Option<&Menu> {
        self.picks.menu.as_ref()
    }

    /// Open the menu on the entry under `key` at `at`; from the keyboard its
    /// keys start on the first item that works. Whether it opened: an entry
    /// with nothing to offer has no menu.
    pub(in crate::ui) fn open_menu(&mut self, key: u64, at: LogicalPoint, keyboard: bool) -> bool {
        let Some(item) = self.row(key) else {
            return false;
        };
        let items = Acts::of(&item.row).items();
        if items.is_empty() {
            return false;
        }
        let selected = keyboard.then(|| items.iter().position(|action| action.enabled)).flatten();
        self.cursor = Some(key);
        self.picks.menu = Some(Menu { key, at, selected });
        true
    }

    /// Close the menu. Whether one was open.
    pub(in crate::ui) fn close_menu(&mut self) -> bool {
        self.picks.menu.take().is_some()
    }

    /// The entry and the act of the menu's item `index`, when the entry is
    /// still shown and the item can be done.
    pub(in crate::ui) fn menu_action(&self, index: usize) -> Option<(u64, RowAction)> {
        let key = self.picks.menu.as_ref()?.key;
        let action = Acts::of(&self.row(key)?.row).items().get(index).copied()?;
        action.enabled.then_some((key, action))
    }

    /// The entry and the act of the item the menu's keys are on.
    pub(in crate::ui) fn menu_selected_action(&self) -> Option<(u64, RowAction)> {
        self.menu_action(self.picks.menu.as_ref()?.selected?)
    }

    /// Whether the entry under `key` offers `act` now and can do it: what
    /// the sheet's buttons ask before they run.
    pub(in crate::ui) fn offers(&self, key: u64, act: RowAct) -> bool {
        self.row(key).is_some_and(|item| Acts::of(&item.row).items().iter().any(|action| action.act == act && action.enabled))
    }

    /// Step the menu's keys. Whether they moved.
    pub(in crate::ui) fn step_menu(&mut self, forward: bool) -> bool {
        let Some(menu) = self.picks.menu.as_ref() else {
            return false;
        };
        let enabled: Vec<bool> = self.row(menu.key).map(|item| Acts::of(&item.row).items().iter().map(|action| action.enabled).collect()).unwrap_or_default();
        self.picks.menu.as_mut().is_some_and(|menu| !enabled.is_empty() && menu.step(forward, &enabled))
    }
}
