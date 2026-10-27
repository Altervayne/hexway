//! The keys an open context menu takes, and closing it with the inline
//! confirm it holds.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::confirm::ConfirmPlace;
use super::super::{Start, StartKey, StartOutcome};

impl Start {
    /// A key while a menu is open: Up and Down move (in a text field's menu
    /// round its ends, stepping over the rows that are off), Enter runs,
    /// Right and Left open and close a cascade, an open cascade takes the
    /// keys it opened by, and Tab closes the menu, the focus back on what
    /// opened it; anything else does nothing.
    pub(in crate::ui::start) fn menu_key(&mut self, key: StartKey) -> StartOutcome {
        if key == StartKey::Enter && self.menu_enter_held {
            return StartOutcome::unchanged();
        }
        if key == StartKey::Tab {
            let opener = self.arrange.menu.as_ref().and_then(|menu| menu.opener);
            self.close_menu();
            self.focus = opener.or(self.focus);
            return StartOutcome::redraw(true);
        }
        if let Some(outcome) = self.cascade_key(key).or_else(|| self.cascade_parent_key(key)) {
            return outcome;
        }
        let Some(menu) = self.arrange.menu.as_mut() else {
            return StartOutcome::unchanged();
        };
        let count = menu.rows.len();
        match key {
            StartKey::Up | StartKey::Down => {
                let step: isize = if key == StartKey::Up { -1 } else { 1 };
                let next = match (menu.selected, menu.field) {
                    (selected, Some(_)) => {
                        let from = selected.map_or(if step > 0 { -1 } else { count as isize }, |at| at as isize);
                        (1..=count as isize)
                            .map(|turn| (from + step * turn).rem_euclid(count as isize) as usize)
                            .find(|at| menu.rows[*at].action.is_some())
                            .unwrap_or(selected.unwrap_or(0))
                    }
                    // A well's header and headings are stepped over.
                    (selected, None) => {
                        let from = selected.map_or(if step > 0 { -1 } else { count as isize }, |at| at as isize);
                        (1..count as isize)
                            .map(|turn| from + step * turn)
                            .take_while(|at| (0..count as isize).contains(at))
                            .map(|at| at as usize)
                            .find(|at| menu.rows[*at].is_selectable())
                            .or(selected)
                            .unwrap_or(0)
                    }
                };
                if menu.selected == Some(next) {
                    return StartOutcome::unchanged();
                }
                menu.selected = Some(next);
                self.motion.menu_repaint();
                self.follow_menu_selection();
                StartOutcome::redraw(true)
            }
            StartKey::Enter => match menu.selected {
                Some(row) => self.activate_menu_row(row, Instant::now()),
                None => StartOutcome::unchanged(),
            },
            // On a recent or frequent item, its own choices.
            StartKey::ContextMenu => match menu.selected {
                Some(row) => self.open_item_choices(row, false, true),
                None => StartOutcome::unchanged(),
            },
            _ => StartOutcome::unchanged(),
        }
    }

    /// Close the open menu, and its cascade with it.
    pub(in crate::ui::start) fn close_menu(&mut self) -> bool {
        let closed = self.arrange.menu.take().is_some();
        if self.panels.more_open.take().is_some() {
            self.motion.page_changed_in_place();
        }
        if closed {
            if matches!(&self.confirm, Some(confirm) if matches!(confirm.place, ConfirmPlace::Context(_)))
            {
                self.confirm = None;
            }
            self.motion.menu_changed();
        }
        closed
    }
}
