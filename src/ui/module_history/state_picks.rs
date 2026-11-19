//! What the person picked in the history window, all by the entry's key:
//! the selection, the entry the detail sheet is on (the one selected entry,
//! unless the sheet was dismissed), the entry a context menu is open on, and
//! the last click for a double click. Escape peels these in order: an open
//! confirm, the menu, the sheet, the selection. A list that changes drops the keys it no longer
//! holds and, with them, a sheet or a menu whose entry is gone. The view
//! (grid or list) and the width the grid's columns follow are here too.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::grid::{HistoryView, ThumbBox, has_grid};
use super::layout::{Line, main_width};
use super::menu::Menu;
use super::model::WindowItem;
use super::selection::Selection;
use super::state::HistoryWindowState;
use crate::render::LogicalPoint;
use crate::ui::start::StartModifiers;
use crate::ui::status::RowThumb;

/// How far a second click may land from the first and still be its double.
const DOUBLE_CLICK_REACH: f32 = 4.0;

/// The window's picks.
#[derive(Debug)]
pub(super) struct Picks {
    pub(super) selection: Selection,
    /// The entry whose sheet was put away, until another pick.
    pub(super) dismissed: Option<u64>,
    pub(super) menu: Option<Menu>,
    /// The last click: the entry, when, and where it was pressed.
    last_click: Option<(u64, Instant, LogicalPoint)>,
    /// The entry, the time and the place of a click that docked or undocked
    /// the column, whose second click lands in the new layout.
    reflowed: Option<(u64, Instant, LogicalPoint)>,
    /// The keys held and the place of the last press, which the click that
    /// follows reads.
    modifiers: StartModifiers,
    press_at: LogicalPoint,
    /// How soon a second click opens: the system's double-click time, which
    /// the window is told; Windows' usual until then.
    double_click: Duration,
}

impl Default for Picks {
    fn default() -> Picks {
        Picks {
            selection: Selection::default(),
            dismissed: None,
            menu: None,
            last_click: None,
            reflowed: None,
            modifiers: StartModifiers::default(),
            press_at: LogicalPoint { x: 0.0, y: 0.0 },
            double_click: Duration::from_millis(500),
        }
    }
}

impl HistoryWindowState {
    pub(in crate::ui) fn view(&self) -> HistoryView {
        self.view
    }

    /// Show the entries as `view`. Whether it was another.
    pub(in crate::ui) fn set_view(&mut self, view: HistoryView) -> bool {
        if self.view == view {
            return false;
        }
        self.view = view;
        self.changed_view();
        true
    }

    /// Whether the strip shows the view toggle: the filter has a grid.
    pub(in crate::ui) fn shows_toggle(&self) -> bool {
        has_grid(self.filter)
    }

    /// The box the pictures of the rows on screen draw in: a cell's well in
    /// a grid, a row's otherwise.
    pub(in crate::ui) fn thumb_box(&self) -> ThumbBox {
        if self.columns().is_some() { ThumbBox::Cell } else { ThumbBox::Row }
    }

    /// Take the picture the sheet's preview draws, with the entry it is of.
    /// Whether it changed.
    pub(in crate::ui) fn set_preview(&mut self, preview: Option<(u64, RowThumb)>) -> bool {
        std::mem::replace(&mut self.preview, preview) != preview
    }

    /// Whether the list is laid out as a grid now.
    pub(in crate::ui) fn is_grid(&self) -> bool {
        self.columns().is_some()
    }

    /// The window is `window` wide: the columns follow its main area, and
    /// the column the sheet docks in.
    pub(in crate::ui) fn resized(&mut self, window: f32) {
        let before = self.shape(None);
        self.width = main_width(window);
        self.reflow(before);
    }

    // ===============
    //  The selection.
    // ===============

    /// The keys of the entries shown, in the order shown.
    pub(super) fn shown_keys(&self) -> Vec<u64> {
        self.shown.iter().filter_map(|place| self.model.item(*place)).map(|item| item.row.key).collect()
    }

    pub(in crate::ui) fn is_selected(&self, key: u64) -> bool {
        self.picks.selection.contains(key)
    }

    pub(in crate::ui) fn selection_len(&self) -> usize {
        self.picks.selection.len()
    }

    /// A click on `key` held with `modifiers`: Shift takes the run from the
    /// anchor, Ctrl toggles, else it is the only one selected. The cursor
    /// goes there. Whether this click made a double click, which opens.
    pub(in crate::ui) fn pick(&mut self, key: u64, modifiers: StartModifiers, now: Instant) -> bool {
        let plain = !modifiers.shift && !modifiers.control;
        let within = self.picks.double_click;
        let double = plain && self.picks.last_click.is_some_and(|(held, at, _)| held == key && now.saturating_duration_since(at) <= within);
        let before = self.shape(Some(key));
        self.cursor = Some(key);
        self.picks.dismissed = None;
        match (modifiers.shift, modifiers.control) {
            (true, _) => {
                let order = self.shown_keys();
                self.picks.selection.extend_to(key, &order);
            }
            (false, true) => self.picks.selection.toggle(key),
            (false, false) => self.picks.selection.only(key),
        }
        let moved = self.reflow(before);
        self.picks.reflowed = (moved && !double).then_some((key, now, self.picks.press_at));
        self.picks.last_click = (!double).then_some((key, now, self.picks.press_at));
        double
    }

    /// A press that comes within the double-click time of a click that moved
    /// the cells (docked or undocked the column), and at the same place, is
    /// that click's second: the entry the first picked, wherever it sits now,
    /// and the double click is used up. `None` for any other press, which
    /// only forgets the first.
    pub(in crate::ui) fn double_after_reflow(&mut self, modifiers: StartModifiers, now: Instant, here: LogicalPoint) -> Option<u64> {
        let (key, at, point) = self.picks.reflowed.take()?;
        let plain = !modifiers.shift && !modifiers.control;
        let within = now.saturating_duration_since(at) <= self.picks.double_click;
        let near = (point.x - here.x).abs() <= DOUBLE_CLICK_REACH && (point.y - here.y).abs() <= DOUBLE_CLICK_REACH;
        if !(plain && within && near && self.row(key).is_some()) {
            return None;
        }
        self.picks.last_click = None;
        Some(key)
    }

    /// A press on the sheet's plate that is the second click of a double
    /// click on the entry the sheet is on: its cell slid from under the
    /// first click, so the second landed on the sheet. The entry's key when
    /// it is, and the double click is used up.
    pub(in crate::ui) fn double_on_sheet(&mut self, now: Instant) -> Option<u64> {
        let key = self.sheet_key()?;
        let (held, at, point) = self.picks.last_click?;
        let here = self.picks.press_at;
        let near = (point.x - here.x).abs() <= DOUBLE_CLICK_REACH && (point.y - here.y).abs() <= DOUBLE_CLICK_REACH;
        if held != key || !near || now.saturating_duration_since(at) > self.picks.double_click {
            return None;
        }
        self.picks.last_click = None;
        Some(key)
    }

    /// The system's double-click time.
    pub(in crate::ui) fn set_double_click(&mut self, within: Duration) {
        self.picks.double_click = within;
    }

    /// Toggle the entry under the cursor, as Space does. Whether it was on
    /// one.
    pub(in crate::ui) fn toggle_cursor(&mut self) -> bool {
        let Some(key) = self.cursor.filter(|key| self.cursor_index_of(*key).is_some()) else {
            return false;
        };
        let before = self.shape(Some(key));
        self.picks.dismissed = None;
        self.picks.selection.toggle(key);
        self.reflow(before);
        true
    }

    /// Select everything shown. Whether there was anything.
    pub(in crate::ui) fn select_all(&mut self) -> bool {
        let (order, before) = (self.shown_keys(), self.shape(None));
        self.picks.dismissed = None;
        self.picks.selection.select_all(&order);
        self.reflow(before);
        !order.is_empty()
    }

    /// Select nothing. Whether anything was selected.
    pub(in crate::ui) fn select_none(&mut self) -> bool {
        let before = self.shape(None);
        self.picks.dismissed = None;
        let was = self.picks.selection.clear();
        self.reflow(before);
        was
    }

    // ===============
    //  The sheet.
    // ===============

    /// The key of the entry the sheet shows: the one selected entry, while
    /// its kind has a sheet and it was not put away.
    pub(in crate::ui) fn sheet_key(&self) -> Option<u64> {
        let key = self.picks.selection.single().filter(|key| self.picks.dismissed != Some(*key))?;
        self.row(key).filter(|item| item.kind.has_sheet()).map(|item| item.row.key)
    }

    /// The entry the sheet shows.
    pub(in crate::ui) fn sheet(&self) -> Option<&WindowItem> {
        self.row(self.sheet_key()?)
    }

    /// Put the sheet away. Whether one was showing.
    pub(in crate::ui) fn dismiss_sheet(&mut self) -> bool {
        let Some(key) = self.sheet_key() else {
            return false;
        };
        let before = self.shape(Some(key));
        self.picks.dismissed = Some(key);
        self.reflow(before);
        true
    }

    /// The column of the cell under `key` in the grid.
    pub(super) fn column_of(&self, key: u64) -> Option<usize> {
        let place = self.shown[self.cursor_index_of(key)?];
        self.placed.iter().find_map(|placed| match placed.line {
            Line::Cells { section, first, count } => {
                let cells = self.sections.get(section)?.items.get(first..first + count)?;
                cells.iter().position(|held| *held == place)
            }
            _ => None,
        })
    }

    /// The entry the keys act on (Enter, Ctrl+C): the one under the cursor,
    /// and with two or more selected only while it is one of them.
    pub(in crate::ui) fn acting_row(&self) -> Option<&WindowItem> {
        let item = self.cursor_row()?;
        (self.picks.selection.len() < 2 || self.picks.selection.contains(item.row.key)).then_some(item)
    }

    /// The keys held at the press the next click comes from.
    pub(in crate::ui) fn note_press(&mut self, modifiers: StartModifiers, at: LogicalPoint) {
        self.picks.modifiers = modifiers;
        self.picks.press_at = at;
    }

    pub(in crate::ui) fn press_modifiers(&self) -> StartModifiers {
        self.picks.modifiers
    }

    // ===============
    //  Escape, and a list that changed.
    // ===============

    /// Escape: close an open confirm, else the menu, else put the sheet
    /// away, else select nothing. Whether any of them was there to go.
    pub(in crate::ui) fn escape(&mut self) -> bool {
        self.cancel_confirm() || self.close_menu() || self.dismiss_sheet() || self.select_none()
    }

    /// Let go of every pick whose entry the list no longer shows: the
    /// selection shrinks, a menu or a sheet on an entry that went closes.
    pub(super) fn prune_picks(&mut self) {
        let keys = self.shown_keys();
        self.picks.selection.retain(|key| keys.contains(&key));
        if self.picks.menu.is_some_and(|menu| !keys.contains(&menu.key)) {
            self.picks.menu = None;
        }
        self.picks.dismissed = self.picks.dismissed.filter(|key| keys.contains(key));
        self.picks.last_click = self.picks.last_click.filter(|(key, ..)| keys.contains(key));
        self.picks.reflowed = self.picks.reflowed.filter(|(key, ..)| keys.contains(key));
        self.settle_lines();
    }
}
