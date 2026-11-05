//! Start's keyboard. Esc cancels the top transient first (a drag or a resize,
//! a menu, an inline confirm, a name field, the power menu, the picked tiles,
//! the letter grid, an open group, edit mode), and otherwise closes Start
//! from anywhere. A field's own menu takes the keys before its field. A character
//! goes to the name field while one is open, and otherwise to the query;
//! while the query holds text, the keys edit it and move the result
//! selection, kept in view, and Home's state waits untouched; otherwise Home
//! takes them (`home_keys`). A held Enter acts once: its auto-repeat runs
//! nothing, and an inline confirm it opened arms only once it is up.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::catalog::{CONFIRM_ROW_HEIGHT, ROW_HEIGHT, ResultLine, find};
use super::confirm::Confirm;
use super::geometry::RESULTS_PADDING;
use super::window_results::windows_lines;
use super::{Start, StartAction, StartKey, StartKeyEvent, StartModifiers, StartOutcome, Target};
use crate::ui::controls::{TextCommand, text_command};

/// Ctrl+Enter on an answer card: open the answer in the converter window.
pub(super) const OPEN_IN_CONVERTER: (StartKey, StartModifiers) =
    (StartKey::Enter, StartModifiers { shift: false, control: true, alt: false });

impl Start {
    /// Fold one key into Start.
    pub fn on_key(&mut self, event: StartKeyEvent) -> StartOutcome {
        self.on_key_at(event, Instant::now())
    }

    /// Fold one key into Start at `now`.
    pub(super) fn on_key_at(&mut self, event: StartKeyEvent, now: Instant) -> StartOutcome {
        if self.closing {
            return StartOutcome::unchanged();
        }
        if self.runs.ask.is_some() {
            return self.ask_key(event, now);
        }
        if self.picker.open.is_some() {
            if let Some(outcome) = self.picker_key(event) {
                return outcome;
            }
        }
        let (key, modifiers) = match event {
            StartKeyEvent::Character(character) => {
                if self.arrange.name.is_some() {
                    return self.name_character(character);
                }
                self.close_transients();
                let changed = self.query.insert(&character.to_string());
                return self.after_query_edit(changed);
            }
            StartKeyEvent::Released(key) => return self.key_released(key),
            StartKeyEvent::Pressed {
                key: StartKey::Enter,
                modifiers,
                repeat,
            } => {
                self.enter_down = true;
                if let Some(confirm) = self.confirm.as_mut() {
                    confirm.enter_pressed(now);
                }
                if repeat {
                    return StartOutcome::unchanged();
                }
                (StartKey::Enter, modifiers)
            }
            StartKeyEvent::Pressed { key, modifiers, .. } => (key, modifiers),
        };
        self.activation_shift = modifiers.shift;
        if key == StartKey::Escape {
            return self.escape(now);
        }
        if self.arrange.dragging() {
            return StartOutcome::unchanged();
        }
        // A field's own menu, open over it, takes the keys first.
        if self.arrange.menu.as_ref().is_some_and(|menu| menu.field.is_some()) {
            return self.menu_key(key);
        }
        if self.arrange.name.is_some() {
            return self.name_key(key, modifiers);
        }
        match key {
            StartKey::Paste => StartOutcome::action(StartAction::Paste),
            StartKey::SelectAll => StartOutcome::redraw(self.query.select_all()),
            StartKey::Copy => self.query_command(TextCommand::Copy),
            StartKey::Cut => self.query_command(TextCommand::Cut),
            // While results show, Ctrl+Z and Ctrl+Y are the query's, never the
            // layout's history.
            StartKey::Undo if self.in_results() => self.query_command(TextCommand::Undo),
            StartKey::Redo if self.in_results() => self.query_command(TextCommand::Redo),
            // With Lock Start layout on, history walks only in edit mode.
            StartKey::Undo | StartKey::Redo
                if self.arrange.layout_locked && !self.arrange.editing =>
            {
                StartOutcome::unchanged()
            }
            StartKey::Undo => StartOutcome::action(StartAction::Undo),
            StartKey::Redo => StartOutcome::action(StartAction::Redo),
            _ if self.confirm.is_some() || self.power_menu_open => {
                self.transient_key(key, modifiers.shift)
            }
            _ if self.arrange.menu.is_some() => self.menu_key(key),
            _ if self.in_results() => self.results_key(key, modifiers),
            _ => self.home_key(key, modifiers),
        }
    }

    /// A command key came up. Enter coming up can arm an open confirm.
    fn key_released(&mut self, key: StartKey) -> StartOutcome {
        if key != StartKey::Enter {
            return StartOutcome::unchanged();
        }
        self.enter_down = false;
        self.menu_enter_held = false;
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

    /// Esc: the top transient goes, else Start closes.
    fn escape(&mut self, now: Instant) -> StartOutcome {
        if self.arrange.dragging() {
            if self.arrange.tab_drag.take().is_some() || self.cancel_side_drag() {
                self.motion.page_changed_in_place();
            }
            self.cancel_drag(now);
            return StartOutcome {
                redraw: true,
                action: StartAction::None,
                deadline: self.deadline(),
            };
        }
        if let Some(outcome) = self.escape_menu() {
            return outcome;
        }
        if self.confirm.take().is_some() {
            self.motion.menu_repaint();
            return StartOutcome::redraw(true);
        }
        if self.close_name_field().is_some() {
            return StartOutcome::redraw(true);
        }
        if self.power_menu_open {
            self.power_menu_open = false;
            self.focus = Some(Target::Power);
            self.motion.menu_changed();
            return StartOutcome::redraw(true);
        }
        if !self.arrange.selection.is_empty() && !self.in_results() {
            self.arrange.selection.clear();
            self.motion.page_changed_in_place();
            return StartOutcome::redraw(true);
        }
        if let Some(view) = self.arrange.all_apps.as_mut().filter(|view| view.letters) {
            view.letters = false;
            return StartOutcome::redraw(true);
        }
        if self.arrange.folder.is_some() && !self.in_results() {
            return self.close_folder();
        }
        if self.arrange.editing && !self.in_results() {
            return self.leave_edit_mode();
        }
        StartOutcome::action(StartAction::Close)
    }

    pub(super) fn close_transients(&mut self) {
        if self.power_menu_open || self.confirm.is_some() {
            self.power_menu_open = false;
            self.confirm = None;
            self.motion.menu_changed();
        }
        self.close_menu();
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
        // The first typed character leaves Win+T's view for a normal search.
        self.windows_view &= self.query.is_empty();
        self.lines = if self.windows_view {
            windows_lines(&self.searched())
        } else {
            find(self.query.text(), &self.searched())
        };
        self.selected = self.lines.iter().position(ResultLine::is_selectable);
        self.scroll = 0.0;
        self.confirm = None;
    }

    // =========
    //  Results.
    // =========

    fn results_key(&mut self, key: StartKey, modifiers: StartModifiers) -> StartOutcome {
        if let Some(command) = text_command(key, modifiers) {
            return self.query_command(command);
        }
        match key {
            StartKey::Up => self.move_selection(-1),
            StartKey::Down => self.move_selection(1),
            StartKey::PageUp => self.move_selection(-5),
            StartKey::PageDown => self.move_selection(5),
            StartKey::Enter => self.results_enter(modifiers),
            StartKey::ContextMenu => {
                let Some(index) = self.selected else {
                    return StartOutcome::unchanged();
                };
                let anchor = self
                    .hits
                    .iter()
                    .find(|(_, target)| *target == Target::Row(index))
                    .map_or(
                        crate::render::LogicalPoint { x: 300.0, y: 300.0 },
                        |(bounds, _)| crate::render::LogicalPoint {
                            x: bounds.left + 200.0,
                            y: (bounds.top + bounds.bottom) / 2.0,
                        },
                    );
                self.open_menu_on(Some(Target::Row(index)), anchor)
            }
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

    /// The total height of the results lines.
    pub(super) fn content_height(&self) -> f32 {
        self.lines.iter().map(ResultLine::height).sum::<f32>()
            + self
                .confirm
                .as_ref()
                .map_or(0.0, |_| CONFIRM_ROW_HEIGHT - ROW_HEIGHT)
    }

    /// The furthest the results scroll.
    pub(super) fn maximum_scroll(&self) -> f32 {
        let viewport = self.geometry().results.height() - RESULTS_PADDING;
        (self.content_height() - viewport).max(0.0)
    }

    /// Scroll so the selected line is fully in view.
    pub(super) fn scroll_selection_into_view(&mut self) {
        let Some(selected) = self.selected else {
            return;
        };
        let top: f32 = self.lines[..selected].iter().map(ResultLine::height).sum();
        let height = self.lines[selected].height()
            + self
                .confirm
                .as_ref()
                .map_or(0.0, |_| CONFIRM_ROW_HEIGHT - ROW_HEIGHT);
        let viewport = self.geometry().results.height() - RESULTS_PADDING;
        if top < self.scroll {
            self.scroll = top;
        } else if top + height > self.scroll + viewport {
            self.scroll = top + height - viewport;
        }
        self.scroll = self.scroll.clamp(0.0, self.maximum_scroll());
    }
}
