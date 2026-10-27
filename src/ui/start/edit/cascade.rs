//! A cascade: a menu row whose own rows open on a second plate beside the
//! menu, toward the grid column. It opens after the pointer rests on its row
//! for the menu delay, or at once on a click, Right or Enter; a glide toward
//! the open cascade crosses other rows without swapping it, and a rest on
//! another row swaps it, or closes it on a row that has none. Opened from
//! the keyboard it takes the keys on its first row: Up and Down move in it,
//! Left and Right between the columns of one wrapped on a short Start, Enter
//! runs its row, and Left from its first column, or Esc, closes it alone.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::{Start, StartKey, StartOutcome, Target};
use super::menu_row::{MenuAction, MenuRow};

/// How long the pointer rests on a row before its cascade opens, or another
/// closes: Windows' own menu delay.
pub(in crate::ui::start) const CASCADE_DELAY: Duration = Duration::from_millis(400);

/// An open cascade.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui::start) struct Cascade {
    /// The menu row it opened from.
    pub(in crate::ui::start) parent: usize,
    pub(in crate::ui::start) rows: Vec<MenuRow>,
    pub(in crate::ui::start) selected: Option<usize>,
    /// The keyboard moves in it.
    pub(in crate::ui::start) keyboard: bool,
}

/// The menu row the pointer rests on, and when that rest is long enough.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::start) struct MenuRest {
    pub(in crate::ui::start) row: usize,
    pub(in crate::ui::start) due: Instant,
}

impl Start {
    /// Open the cascade of the menu row `row`; opened by the keyboard, on
    /// its first row.
    pub(in crate::ui::start) fn open_cascade(&mut self, row: usize, keyboard: bool) -> StartOutcome {
        let held = self.arrange.menu.as_ref().and_then(|menu| menu.rows.get(row));
        let Some(Some(MenuAction::Cascade(rows))) = held.map(|held| held.action.clone()) else {
            return StartOutcome::unchanged();
        };
        self.open_cascade_rows(row, rows, keyboard)
    }

    /// Open `rows` as a cascade beside the menu row `row`; opened by the
    /// keyboard, on its first row.
    pub(in crate::ui::start) fn open_cascade_rows(&mut self, row: usize, rows: Vec<MenuRow>, keyboard: bool) -> StartOutcome {
        let Some(menu) = self.arrange.menu.as_mut() else {
            return StartOutcome::unchanged();
        };
        menu.selected = Some(row);
        menu.rest = None;
        menu.cascade = Some(Cascade {
            parent: row,
            rows,
            selected: keyboard.then_some(0),
            keyboard,
        });
        self.motion.menu_repaint();
        StartOutcome::redraw(true)
    }

    /// Close the open cascade alone. Reports whether one was open.
    pub(in crate::ui::start) fn close_cascade(&mut self) -> bool {
        let closed = self.arrange.menu.as_mut().and_then(|menu| menu.cascade.take()).is_some();
        if closed {
            self.motion.menu_repaint();
        }
        closed
    }

    /// Close the open cascade from the keyboard, the menu's selection back
    /// on its row. Reports whether one was open.
    pub(in crate::ui::start) fn return_from_cascade(&mut self) -> bool {
        let Some(menu) = self.arrange.menu.as_mut() else {
            return false;
        };
        if let Some(cascade) = &menu.cascade {
            menu.selected = Some(cascade.parent);
        }
        self.close_cascade()
    }

    /// The pointer moved over the open menu at `now`: on a row of the menu
    /// its rest starts again; on a row of the cascade that row is selected
    /// and no rest goes on; anywhere else no rest goes on either, since only
    /// a rest on a row swaps or closes the cascade.
    pub(in crate::ui::start) fn menu_pointer_moved(&mut self, now: Instant) {
        let hover = self.hover;
        let Some(menu) = self.arrange.menu.as_mut() else {
            return;
        };
        match hover {
            Some(Target::ContextRow(row)) => {
                menu.rest = Some(MenuRest {
                    row,
                    due: now + CASCADE_DELAY,
                });
            }
            Some(Target::CascadeRow(row)) => {
                menu.rest = None;
                if let Some(cascade) = menu.cascade.as_mut().filter(|cascade| cascade.selected != Some(row)) {
                    cascade.selected = Some(row);
                    self.motion.menu_repaint();
                }
            }
            _ => menu.rest = None,
        }
    }

    /// When the pointer's rest on a menu row is long enough.
    pub(in crate::ui::start) fn menu_rest_deadline(&self) -> Option<Instant> {
        self.arrange.menu.as_ref()?.rest.map(|rest| rest.due)
    }

    /// A rest long enough by `now`: the row's own cascade opens in place of
    /// another, and a row with none closes the one open.
    pub(in crate::ui::start) fn settle_menu_rest(&mut self, now: Instant) {
        let Some(menu) = self.arrange.menu.as_mut() else {
            return;
        };
        let Some(rest) = menu.rest.filter(|rest| now >= rest.due) else {
            return;
        };
        menu.rest = None;
        if menu.selected != Some(rest.row) {
            return;
        }
        let opens = menu.rows.get(rest.row).is_some_and(MenuRow::opens_cascade);
        let open = menu.cascade.as_ref().map(|cascade| cascade.parent);
        if opens && open != Some(rest.row) {
            self.open_cascade(rest.row, false);
        } else if !opens && open.is_some() {
            self.close_cascade();
        }
    }

    /// A key while the cascade has the keyboard; `None` when it does not.
    pub(in crate::ui::start) fn cascade_key(&mut self, key: StartKey) -> Option<StartOutcome> {
        let per_column = self.cascade_layout()?.2;
        let cascade = self.arrange.menu.as_mut()?.cascade.as_mut().filter(|cascade| cascade.keyboard)?;
        let count = cascade.rows.len();
        let current = cascade.selected.unwrap_or(0);
        let column = current / per_column.max(1);
        let next = match key {
            StartKey::Up => current.saturating_sub(1),
            StartKey::Down => (current + 1).min(count.saturating_sub(1)),
            StartKey::Right if (column + 1) * per_column < count => (current + per_column).min(count - 1),
            StartKey::Left if column > 0 => current - per_column,
            StartKey::Left => {
                self.return_from_cascade();
                return Some(StartOutcome::redraw(true));
            }
            StartKey::Enter => return Some(self.activate_cascade_row(current, Instant::now())),
            StartKey::ContextMenu => return Some(self.open_item_choices(current, true, true)),
            _ => current,
        };
        if next != current || cascade.selected.is_none() {
            cascade.selected = Some(next);
            self.motion.menu_repaint();
        }
        Some(StartOutcome::redraw(true))
    }

    /// The parent menu's keys around its cascade: Right opens a row's
    /// cascade on its first row, Left closes one open, and moving off its
    /// row closes it. `None` for a key it leaves to the menu.
    pub(in crate::ui::start) fn cascade_parent_key(&mut self, key: StartKey) -> Option<StartOutcome> {
        let menu = self.arrange.menu.as_ref()?;
        let selected = menu.selected?;
        match key {
            StartKey::Right if menu.rows.get(selected).is_some_and(MenuRow::opens_cascade) => {
                Some(self.open_cascade(selected, true))
            }
            StartKey::Left if menu.cascade.is_some() => {
                self.return_from_cascade();
                Some(StartOutcome::redraw(true))
            }
            _ => None,
        }
    }

    /// Close the cascade when the menu's selection left its row.
    pub(in crate::ui::start) fn follow_menu_selection(&mut self) {
        let left = self.arrange.menu.as_ref().is_some_and(|menu| {
            menu.cascade.as_ref().is_some_and(|cascade| menu.selected != Some(cascade.parent))
        });
        if left {
            self.close_cascade();
        }
    }

    /// Run the cascade's row at `row`, closing the menu with it.
    pub(in crate::ui::start) fn activate_cascade_row(&mut self, row: usize, began: Instant) -> StartOutcome {
        let action = self
            .arrange
            .menu
            .as_ref()
            .and_then(|menu| menu.cascade.as_ref())
            .and_then(|cascade| cascade.rows.get(row))
            .and_then(|held| held.action.clone());
        match action {
            Some(action) => self.run_menu_action(action, began),
            None => StartOutcome::unchanged(),
        }
    }
}
