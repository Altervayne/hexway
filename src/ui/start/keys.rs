//! Start's keyboard. Esc cancels the top transient first (an inline confirm,
//! the power menu), and otherwise closes Start from anywhere. A character
//! always goes to the query; while it holds text, the keys edit it and move
//! the result selection, and Home's state waits untouched; otherwise Home takes
//! them (`home_keys`). A held Enter acts once: its auto-repeat runs nothing,
//! and an inline confirm it opened arms only once it is up.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::catalog::{ResultLine, find};
use super::confirm::Confirm;
use super::{Start, StartAction, StartKey, StartKeyEvent, StartOutcome};

impl Start {
    /// Fold one key into Start.
    pub fn on_key(&mut self, event: StartKeyEvent) -> StartOutcome {
        if self.closing {
            return StartOutcome::unchanged();
        }
        let key = match event {
            StartKeyEvent::Character(character) => {
                self.close_transients();
                let changed = self.query.insert(&character.to_string());
                return self.after_query_edit(changed);
            }
            StartKeyEvent::Released(key) => return self.key_released(key),
            StartKeyEvent::Pressed {
                key: StartKey::Enter,
                shift,
                repeat,
            } => {
                self.enter_down = true;
                if let Some(confirm) = self.confirm.as_mut() {
                    confirm.enter_pressed(Instant::now());
                }
                if repeat {
                    return StartOutcome::unchanged();
                }
                (StartKey::Enter, shift)
            }
            StartKeyEvent::Pressed { key, shift, .. } => (key, shift),
        };
        match key {
            (StartKey::Escape, _) => self.escape(),
            (StartKey::Paste, _) => StartOutcome::action(StartAction::Paste),
            (StartKey::SelectAll, _) => StartOutcome::redraw(self.query.select_all()),
            (key, shift) if self.confirm.is_some() || self.power_menu_open => {
                self.transient_key(key, shift)
            }
            (key, shift) if self.in_results() => self.results_key(key, shift),
            (key, shift) => self.home_key(key, shift),
        }
    }

    /// A command key came up. Enter coming up can arm an open confirm.
    fn key_released(&mut self, key: StartKey) -> StartOutcome {
        if key != StartKey::Enter {
            return StartOutcome::unchanged();
        }
        self.enter_down = false;
        let was_waiting = self.confirm.as_mut().is_some_and(Confirm::enter_released);
        if !was_waiting {
            return StartOutcome::unchanged();
        }
        self.motion.menu_repaint();
        StartOutcome {
            redraw: true,
            action: StartAction::None,
            deadline: self.deadline(),
        }
    }

    /// Insert pasted text into the query.
    pub fn paste(&mut self, text: &str) -> StartOutcome {
        self.close_transients();
        let changed = self.query.insert(text);
        self.after_query_edit(changed)
    }

    fn escape(&mut self) -> StartOutcome {
        if self.confirm.take().is_some() {
            return StartOutcome::redraw(true);
        }
        if self.power_menu_open {
            self.power_menu_open = false;
            self.motion.menu_changed();
            return StartOutcome::redraw(true);
        }
        StartOutcome::action(StartAction::Close)
    }

    fn close_transients(&mut self) {
        if self.power_menu_open || self.confirm.is_some() {
            self.power_menu_open = false;
            self.confirm = None;
            self.motion.menu_changed();
        }
    }

    /// The query changed: find again; an emptied query shows Home as it was.
    pub(super) fn after_query_edit(&mut self, changed: bool) -> StartOutcome {
        if changed {
            self.motion.key_pressed();
            self.refilter();
        }
        StartOutcome::redraw(changed)
    }

    pub(super) fn refilter(&mut self) {
        self.lines = find(self.query.text(), &self.layout, &self.actions);
        self.selected = self.lines.iter().position(ResultLine::is_selectable);
        self.scroll = 0.0;
        self.confirm = None;
    }

    // =========
    //  Results.
    // =========

    fn results_key(&mut self, key: StartKey, _shift: bool) -> StartOutcome {
        let edited = match key {
            StartKey::Backspace => Some(self.query.backspace()),
            StartKey::Delete => Some(self.query.delete()),
            StartKey::Left => Some(self.query.move_caret(-1)),
            StartKey::Right => Some(self.query.move_caret(1)),
            StartKey::Home => Some(self.query.caret_to_start()),
            StartKey::End => Some(self.query.caret_to_end()),
            _ => None,
        };
        if let Some(changed) = edited {
            let text_changed = matches!(key, StartKey::Backspace | StartKey::Delete);
            if text_changed {
                return self.after_query_edit(changed);
            }
            self.motion.key_pressed();
            return StartOutcome::redraw(changed);
        }
        match key {
            StartKey::Up => self.move_selection(-1),
            StartKey::Down => self.move_selection(1),
            StartKey::PageUp => self.move_selection(-5),
            StartKey::PageDown => self.move_selection(5),
            StartKey::Enter => match self.selected {
                Some(index) => self.activate_line(index, Instant::now()),
                None => StartOutcome::unchanged(),
            },
            _ => StartOutcome::unchanged(),
        }
    }

    /// Move the selection by `step` selectable lines, clamped to the ends.
    pub(super) fn move_selection(&mut self, step: isize) -> StartOutcome {
        let selectable: Vec<usize> = (0..self.lines.len())
            .filter(|index| self.lines[*index].is_selectable())
            .collect();
        let Some(current) = self
            .selected
            .and_then(|selected| selectable.iter().position(|index| *index == selected))
        else {
            return StartOutcome::unchanged();
        };
        let target = (current as isize + step).clamp(0, selectable.len() as isize - 1) as usize;
        let changed = target != current;
        self.selected = Some(selectable[target]);
        if changed {
            self.confirm = None;
            self.scroll_selection_into_view();
        }
        StartOutcome::redraw(changed)
    }
}
