//! What the History panel does with the pointer and the keys. A press and a
//! release on one place click it: a row does its main act, an action does
//! its own, the header's link opens the history window. Open, Show in folder
//! and the link close the panel; Copy and Star keep it open, and a copy of a
//! colour, a measure or a file makes the row say "Copied" at once, while a
//! still's row waits for the application to say how it went. The pointer on a
//! row moves the focus there, and leaving the panel takes it back unless a
//! key put a ring on it. A key moves the ring; Up from the first row and Tab
//! take it to the header's link, which Enter activates. Enter does the
//! focused row's main act and Ctrl+C copies it; Esc closes. A file that
//! cannot be reached leaves its actions greyed, and a click on one does
//! nothing.

// -- Crate Imports --
use super::rows::{RowAct, RowAction};
use super::{HistoryPanel, Target, layout, shifted};
use crate::render::LogicalRect;
use crate::ui::status::panel_input::{PanelAction, PanelKey, PanelOutcome, PanelPointer};

impl HistoryPanel {
    pub fn on_pointer(&mut self, event: PanelPointer) -> PanelOutcome {
        let before = (self.hovered, self.pressed, self.focus);
        match event {
            PanelPointer::Moved(position) => self.hover(position),
            PanelPointer::Exited => {
                self.hovered = None;
                if !self.ring {
                    self.focus = None;
                }
            }
            PanelPointer::Pressed(position) => {
                self.first_wanted = false;
                self.ring = false;
                self.link_focus = false;
                let target = self.target_at(position);
                self.pressed = target.filter(|target| self.clickable(*target));
            }
            PanelPointer::Released(position) => {
                let pressed = self.pressed.take();
                return match (pressed, self.target_at(position)) {
                    (Some(pressed), Some(target)) if pressed == target => self.click(target),
                    _ => PanelOutcome::redraw(true),
                };
            }
            PanelPointer::Menu(_) => return PanelOutcome::redraw(false),
            PanelPointer::Wheel { position, delta } => {
                let scrolled = self.scroll_by_wheel(delta);
                self.hover(position);
                return PanelOutcome::redraw(scrolled || (self.hovered, self.pressed, self.focus) != before);
            }
        }
        PanelOutcome::redraw((self.hovered, self.pressed, self.focus) != before)
    }

    /// The panel opened from the keyboard: the ring goes on the first row,
    /// now or when the list brings one.
    pub fn focus_first_row(&mut self) {
        self.first_wanted = true;
        self.take_first_row();
    }

    /// Put the ring on the first row when a key opened the panel and a row
    /// is there to take it.
    pub(super) fn take_first_row(&mut self) {
        if self.first_wanted && !self.feed.rows.is_empty() {
            (self.first_wanted, self.focus, self.ring, self.first_row) = (false, Some(0), true, 0);
        }
    }

    pub fn on_key(&mut self, key: PanelKey) -> PanelOutcome {
        self.first_wanted = false;
        let count = self.feed.rows.len();
        let page = self.shown().max(1);
        if self.link_focus {
            return match key {
                PanelKey::Escape => PanelOutcome::closing(None),
                PanelKey::Enter => PanelOutcome::closing(Some(PanelAction::OpenHistoryWindow)),
                PanelKey::Down | PanelKey::Tab { .. } if count > 0 => {
                    self.link_focus = false;
                    self.focus = Some(0);
                    self.reveal(0);
                    PanelOutcome::redraw(true)
                }
                _ => PanelOutcome::redraw(false),
            };
        }
        let focus = match (key, self.focus) {
            (PanelKey::Escape, _) => return PanelOutcome::closing(None),
            (PanelKey::Tab { .. }, _) | (PanelKey::Up, Some(0)) => {
                self.link_focus = true;
                self.ring = true;
                return PanelOutcome::redraw(true);
            }
            (PanelKey::Enter, Some(index)) => return self.main_act(index),
            (PanelKey::Copy, Some(index)) => return self.copy_act(index),
            (_, _) if count == 0 => return PanelOutcome::redraw(false),
            (PanelKey::Down, None) | (PanelKey::Home, _) => 0,
            (PanelKey::Up, None) | (PanelKey::End, _) => count - 1,
            (PanelKey::Down, Some(index)) => (index + 1).min(count - 1),
            (PanelKey::Up, Some(index)) => index.saturating_sub(1),
            (PanelKey::PageDown, index) => (index.unwrap_or(0) + page).min(count - 1),
            (PanelKey::PageUp, index) => index.unwrap_or(0).saturating_sub(page),
            _ => return PanelOutcome::redraw(false),
        };
        self.ring = true;
        self.focus = Some(focus);
        self.reveal(focus);
        PanelOutcome::redraw(true)
    }

    /// The pointer moved to `position`: the row under it takes the focus,
    /// without a ring.
    fn hover(&mut self, position: crate::render::LogicalPoint) {
        self.hovered = self.target_at(position);
        if let Some(Target::Row(index) | Target::Action(index, _) | Target::Dead(index)) = self.hovered {
            self.focus = Some(index);
            self.ring = false;
            self.link_focus = false;
        }
    }

    /// The action the pointer is on, with its place in window DIPs.
    pub fn hovered_action(&self) -> Option<(RowAct, LogicalRect)> {
        let Some(Target::Action(index, position)) = self.hovered else {
            return None;
        };
        let row = self.feed.rows.get(index)?;
        let act = row.actions.get(position)?.act;
        let slot = index.checked_sub(self.first_row)?;
        Some((act, shifted(layout::action(slot, position, row.actions.len()), self.origin())))
    }

    /// Whether pressing `target` can end in a click.
    fn clickable(&self, target: Target) -> bool {
        match target {
            Target::Link | Target::Action(..) => true,
            Target::Row(index) => self.feed.rows.get(index).and_then(|row| row.primary).is_some_and(|primary| primary.enabled),
            Target::Dead(_) => false,
        }
    }

    fn click(&mut self, target: Target) -> PanelOutcome {
        match target {
            Target::Link => PanelOutcome::closing(Some(PanelAction::OpenHistoryWindow)),
            Target::Row(index) => self.main_act(index),
            Target::Action(index, position) => {
                match self.feed.rows.get(index).and_then(|row| row.actions.get(position)).copied() {
                    Some(action) if action.enabled => self.act(index, action.act),
                    _ => PanelOutcome::redraw(false),
                }
            }
            Target::Dead(_) => PanelOutcome::redraw(false),
        }
    }

    /// The main act of the row at `index`, when it has one it can do.
    fn main_act(&mut self, index: usize) -> PanelOutcome {
        match self.feed.rows.get(index).and_then(|row| row.primary) {
            Some(RowAction { act, enabled: true }) => self.act(index, act),
            _ => PanelOutcome::redraw(false),
        }
    }

    /// The first copy the row at `index` offers, when it can be done.
    fn copy_act(&mut self, index: usize) -> PanelOutcome {
        let copy = self.feed.rows.get(index).and_then(|row| row.actions.iter().find(|action| action.act.copies()).copied());
        match copy {
            Some(RowAction { act, enabled: true }) => self.act(index, act),
            _ => PanelOutcome::redraw(false),
        }
    }

    /// Ask for `act` on the row at `index`.
    fn act(&mut self, index: usize, act: RowAct) -> PanelOutcome {
        let Some(key) = self.feed.rows.get(index).map(|row| row.key) else {
            return PanelOutcome::redraw(false);
        };
        let action = match act {
            RowAct::Edit => PanelAction::EditHistoryEntry(key),
            RowAct::Open => PanelAction::OpenHistoryEntry(key),
            RowAct::ShowInFolder => PanelAction::ShowHistoryEntry(key),
            RowAct::Copy | RowAct::CopyImage => PanelAction::CopyHistoryEntry(key),
            RowAct::CopyFile => PanelAction::CopyHistoryFile(key),
            RowAct::Star { .. } => PanelAction::StarHistoryEntry(key),
        };
        if act.leaves() {
            return PanelOutcome::closing(Some(action));
        }
        PanelOutcome::asking(action)
    }

    /// Scroll so the row at `index` is in view.
    fn reveal(&mut self, index: usize) {
        let shown = self.shown().max(1);
        if index < self.first_row {
            self.first_row = index;
        } else if index >= self.first_row + shown {
            self.first_row = index + 1 - shown;
        }
    }

    /// Scroll by the wheel: one row a notch, positive away from the person.
    fn scroll_by_wheel(&mut self, delta: i32) -> bool {
        let total = self.wheel_rest.saturating_add(delta);
        let notches = total / 120;
        self.wheel_rest = total % 120;
        let hidden = self.feed.rows.len().saturating_sub(self.shown());
        if notches == 0 || hidden == 0 {
            return false;
        }
        let before = self.first_row;
        self.first_row = (self.first_row as isize - notches as isize).clamp(0, hidden as isize) as usize;
        before != self.first_row
    }
}
