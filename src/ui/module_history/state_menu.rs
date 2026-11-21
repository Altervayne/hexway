//! The context menu in the history window's state: which entry it is open
//! on, where, and the item the keys are on; the acts it and the detail
//! sheet's buttons may run, asked of the entry as the list holds it now.

// -- Crate Imports --
use super::confirm::Asked;
use super::layout::Frame;
use super::menu::{Acts, MENU_WIDTH, Menu, MenuEntry, entries_of, menu_entries};
use super::model::Fact;
use super::sheet::{sheet_boxes, sheet_rect, split_lead};
use super::state::HistoryWindowState;
use crate::render::LogicalPoint;
use crate::ui::status::RowAct;

/// The room between the split button's foot and its menu.
const SPLIT_MENU_GAP: f32 = 4.0;

impl HistoryWindowState {
    pub(in crate::ui) fn menu(&self) -> Option<&Menu> {
        self.picks.menu.as_ref()
    }

    /// Open the menu on the entry under `key` at `at`; from the keyboard its
    /// keys start on the first item that works. Whether it opened: every
    /// entry the list holds offers at least Remove from history.
    pub(in crate::ui) fn open_menu(&mut self, key: u64, at: LogicalPoint, keyboard: bool) -> bool {
        let Some(item) = self.row(key) else {
            return false;
        };
        let (entries, _) = menu_entries(item);
        let selected = keyboard.then(|| entries.iter().position(|entry| entry.enabled())).flatten();
        self.cursor = Some(key);
        self.picks.menu = Some(Menu { key, at, selected, split: false });
        true
    }

    /// Open the one-item menu of the sheet's split Edit button, under the
    /// button's chevron half and right-aligned with it; its key is on Open
    /// when `keyboard`. Whether it opened: only the entry the sheet is on,
    /// a still that leads with Edit and keeps an Open, has one.
    pub(in crate::ui) fn open_split_menu(&mut self, frame: &Frame, keyboard: bool) -> bool {
        let Some(item) = self.sheet() else {
            return false;
        };
        let (key, (lead, pair)) = (item.row.key, Acts::of(&item.row).lead_and_pair());
        let Some(open) = Acts::of(&item.row).split_open().filter(|_| lead.is_some()) else {
            return false;
        };
        let lines = item.facts.iter().filter(|fact| !matches!(fact, Fact::TextNotKept | Fact::TextTooLong)).count();
        let asking = item.deletable && self.confirm().is_some_and(|confirm| confirm.asked == Asked::Delete(key));
        let sheet = frame.dock.unwrap_or_else(|| sheet_rect(frame.main));
        let boxes = sheet_boxes(sheet, lines, (true, pair.len()), item.deletable.then_some(asking));
        let Some(lead) = boxes.lead else {
            return false;
        };
        let more = split_lead(lead).1;
        let at = LogicalPoint { x: more.right - MENU_WIDTH, y: more.bottom + SPLIT_MENU_GAP };
        self.picks.menu = Some(Menu { key, at, selected: keyboard.then_some(0).filter(|_| open.enabled), split: true });
        true
    }

    /// Close the menu. Whether one was open.
    pub(in crate::ui) fn close_menu(&mut self) -> bool {
        self.picks.menu.take().is_some()
    }

    /// The entry and the item at `index` of the menu, when the entry is
    /// still shown and the item can be done.
    pub(in crate::ui) fn menu_action(&self, index: usize) -> Option<(u64, MenuEntry)> {
        let key = self.picks.menu.as_ref()?.key;
        let entry = entries_of(self.picks.menu.as_ref()?, self.row(key)?).0.get(index).copied()?;
        entry.enabled().then_some((key, entry))
    }

    /// The entry and the item the menu's keys are on.
    pub(in crate::ui) fn menu_selected_action(&self) -> Option<(u64, MenuEntry)> {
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
        let enabled: Vec<bool> = self.row(menu.key).map(|item| entries_of(menu, item).0.iter().map(|entry| entry.enabled()).collect()).unwrap_or_default();
        self.picks.menu.as_mut().is_some_and(|menu| !enabled.is_empty() && menu.step(forward, &enabled))
    }
}
