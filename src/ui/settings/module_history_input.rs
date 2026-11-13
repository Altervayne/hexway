//! The keyboard in the history window. Tab walks the rail, the search, the
//! sort, the view toggle where there is one and the list (or the button of an
//! empty list), and over a selection the rail, the link that selects none and
//! the list; typing anywhere goes to the search, and Ctrl+F takes it with its
//! text selected. In the rail Up and Down step the filters; in the list they
//! move the row the keys act on (in a grid the arrows move it across and
//! down), Home, End, Page Up and Page Down go further, Space selects or
//! unselects it, Ctrl+A selects every entry shown, Enter does its main act,
//! Ctrl+C copies it and the menu key opens its context menu; Down in the
//! search goes to the list, and Up from the first row comes back. Esc puts
//! away the menu, then the sheet, then the selection, then empties the
//! search, then closes the window. The pointer beyond a click is in
//! `module_history_pointer`, the picks in `module_history_picks`.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::outcome::{CaptionCommand, SettingsAction, SettingsOutcome};
use super::target::Target;
use crate::ui::controls::{ClipboardWish, TextEdit, text_command};
use crate::ui::module_history::{Empty, HistoryFilter, HistoryWindowState, WindowTarget};
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

impl SettingsView {
    /// Fold one key in.
    pub(super) fn modules_key(&mut self, event: StartKeyEvent) -> SettingsOutcome {
        let outcome = self.modules_key_now(event);
        self.modules_flush_view_change();
        outcome
    }

    fn modules_key_now(&mut self, event: StartKeyEvent) -> SettingsOutcome {
        if self.modules_menu_open() {
            return match event {
                StartKeyEvent::Pressed { key, repeat, .. } => {
                    self.focus_visible = true;
                    self.modules_menu_key(key, repeat)
                }
                _ => SettingsOutcome::unchanged(),
            };
        }
        match event {
            StartKeyEvent::Character(character) => self.modules_character(character),
            StartKeyEvent::Pressed { key, modifiers, repeat } => {
                self.focus_visible = true;
                self.modules_command(key, modifiers, repeat)
            }
            StartKeyEvent::Released(_) => SettingsOutcome::unchanged(),
        }
    }

    /// A character: typed into the search, which takes the focus for it,
    /// except Space, which presses the button with the focus or, in the
    /// list, selects the entry the keys are on. Typing over a selection of
    /// several, which hides the search, ends it first.
    fn modules_character(&mut self, character: char) -> SettingsOutcome {
        let focus = self.modules_focus();
        if focus == Some(WindowTarget::Search) {
            return self.modules_search_edit(|edit| edit.insert(&character.to_string()));
        }
        if character == ' ' {
            return match focus {
                Some(target @ (WindowTarget::Sort | WindowTarget::ClearSearch | WindowTarget::ShowAll | WindowTarget::Toggle | WindowTarget::SelectNone)) => {
                    self.modules_activate(target, Instant::now())
                }
                Some(WindowTarget::List) => SettingsOutcome::redraw(self.modules.as_mut().is_some_and(HistoryWindowState::toggle_cursor)),
                _ => SettingsOutcome::unchanged(),
            };
        }
        if character.is_control() {
            return SettingsOutcome::unchanged();
        }
        if let Some(state) = self.modules.as_mut().filter(|state| state.selection_len() > 1) {
            state.select_none();
        }
        self.focus = Some(Target::ModulesHistory(WindowTarget::Search));
        self.caret = None;
        self.modules_search_edit(|edit| edit.insert(&character.to_string()))
    }

    fn modules_command(&mut self, key: StartKey, modifiers: StartModifiers, repeat: bool) -> SettingsOutcome {
        match key {
            StartKey::Find => return self.modules_take_focus(WindowTarget::Search),
            StartKey::Escape => return self.modules_escape(),
            StartKey::Tab => return self.modules_move_focus(!modifiers.shift),
            StartKey::SelectAll if self.modules_focus() != Some(WindowTarget::Search) => return self.modules_select_all(),
            StartKey::ContextMenu => return self.modules_menu_by_key(),
            // Pasting anywhere pastes into the search, as typing does.
            StartKey::Paste if self.modules_focus() != Some(WindowTarget::Search) => {
                self.focus = Some(Target::ModulesHistory(WindowTarget::Search));
                self.caret = None;
                return self.modules_search_key(key, modifiers, repeat);
            }
            _ => {}
        }
        match self.modules_focus() {
            Some(WindowTarget::Search) => self.modules_search_key(key, modifiers, repeat),
            Some(WindowTarget::Rail) => self.modules_rail_key(key),
            Some(
                target @ (WindowTarget::Sort
                | WindowTarget::ClearSearch
                | WindowTarget::ShowAll
                | WindowTarget::Toggle
                | WindowTarget::SelectNone),
            ) => match key {
                StartKey::Enter if !repeat => self.modules_activate(target, Instant::now()),
                _ => SettingsOutcome::unchanged(),
            },
            _ => self.modules_list_key(key, repeat),
        }
    }

    /// Esc: put away the menu, else the sheet, else the selection; else empty
    /// the search when it holds text, else close the window.
    fn modules_escape(&mut self) -> SettingsOutcome {
        if self.modules.as_mut().is_some_and(HistoryWindowState::escape) {
            return SettingsOutcome::redraw(true);
        }
        if self.modules.as_mut().is_some_and(HistoryWindowState::clear_search) {
            self.focus = Some(Target::ModulesHistory(WindowTarget::Search));
            self.caret = None;
            self.caret_generation += 1;
            return SettingsOutcome::redraw(true);
        }
        SettingsOutcome::action(SettingsAction::Caption(CaptionCommand::Close))
    }

    /// A key in the search: Enter and Down go to the list, the text keys
    /// edit.
    fn modules_search_key(&mut self, key: StartKey, modifiers: StartModifiers, repeat: bool) -> SettingsOutcome {
        match key {
            StartKey::Enter | StartKey::Down => {
                if repeat && key == StartKey::Enter {
                    return SettingsOutcome::unchanged();
                }
                self.modules_enter_list()
            }
            _ => match text_command(key, modifiers) {
                Some(command) => {
                    let mut wish = ClipboardWish::None;
                    let mut outcome = self.modules_search_edit(|edit| {
                        let applied = edit.apply(command);
                        wish = applied.clipboard;
                        applied.changed
                    });
                    outcome.action = match wish {
                        ClipboardWish::None => SettingsAction::None,
                        ClipboardWish::Put(text) => SettingsAction::CopyText(text),
                        ClipboardWish::Fetch => SettingsAction::Paste,
                    };
                    outcome
                }
                None => SettingsOutcome::unchanged(),
            },
        }
    }

    /// Up and Down, Home and End in the rail step the filters.
    fn modules_rail_key(&mut self, key: StartKey) -> SettingsOutcome {
        let Some(state) = self.modules.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        let rail = HistoryFilter::RAIL;
        let at = state.filter.place();
        let next = match key {
            StartKey::Down => (at + 1).min(rail.len() - 1),
            StartKey::Up => at.saturating_sub(1),
            StartKey::Home => 0,
            StartKey::End => rail.len() - 1,
            _ => return SettingsOutcome::unchanged(),
        };
        SettingsOutcome::redraw(state.select_filter(rail[next]))
    }

    /// A key in the list, or with no focus: the arrows and their kin move the
    /// row the keys act on, Enter does its main act, Ctrl+C copies it.
    fn modules_list_key(&mut self, key: StartKey, repeat: bool) -> SettingsOutcome {
        let viewport = self.modules_viewport();
        let Some(state) = self.modules.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        let page = HistoryWindowState::page_rows(viewport);
        let lines = HistoryWindowState::page_lines(viewport);
        let grid = state.is_grid();
        let moved = match key {
            StartKey::Up if state.cursor_on_top() => return self.modules_take_focus(WindowTarget::Search),
            StartKey::Down if grid => state.step_lines(1, viewport),
            StartKey::Up if grid => state.step_lines(-1, viewport),
            StartKey::Right if grid => state.step_cursor(1, viewport),
            StartKey::Left if grid => state.step_cursor(-1, viewport),
            StartKey::PageDown if grid => state.step_lines(lines, viewport),
            StartKey::PageUp if grid => state.step_lines(-lines, viewport),
            StartKey::Down => state.step_cursor(1, viewport),
            StartKey::Up => state.step_cursor(-1, viewport),
            StartKey::PageDown => state.step_cursor(page, viewport),
            StartKey::PageUp => state.step_cursor(-page, viewport),
            StartKey::Home => state.cursor_end(false, viewport),
            StartKey::End => state.cursor_end(true, viewport),
            StartKey::Enter | StartKey::Copy if repeat => return SettingsOutcome::unchanged(),
            StartKey::Enter => {
                let primary = state.acting_row().and_then(|item| Some((item.row.key, item.row.primary?)));
                return match primary.filter(|(_, primary)| primary.enabled) {
                    Some((key, primary)) => self.modules_do(key, primary.act),
                    None => SettingsOutcome::unchanged(),
                };
            }
            StartKey::Copy => {
                let copy = state.acting_row().and_then(|item| {
                    let action = item.row.actions.iter().find(|action| action.act.copies() && action.enabled)?;
                    Some((item.row.key, action.act))
                });
                return match copy {
                    Some((key, act)) => self.modules_do(key, act),
                    None => SettingsOutcome::unchanged(),
                };
            }
            _ => return SettingsOutcome::unchanged(),
        };
        self.focus = Some(Target::ModulesHistory(WindowTarget::List));
        SettingsOutcome::redraw(moved)
    }

    /// Take the focus to the list, the cursor on its first row.
    fn modules_enter_list(&mut self) -> SettingsOutcome {
        let viewport = self.modules_viewport();
        if let Some(state) = self.modules.as_mut() {
            if state.empty().is_none() {
                state.cursor_end(false, viewport);
            }
        }
        self.focus = Some(Target::ModulesHistory(WindowTarget::List));
        self.caret = None;
        SettingsOutcome::redraw(true)
    }

    /// The stops of Tab: the rail, the search, the sort, the view toggle
    /// where the filter has one, then the list or, when it is empty, the
    /// button that fills it again. Over a selection of several the strip is
    /// the selection's: the rail, the link that selects none, the list.
    pub(super) fn modules_stops(&self) -> Vec<WindowTarget> {
        let Some(state) = self.modules.as_ref() else {
            return vec![WindowTarget::Rail];
        };
        if state.selection_len() > 1 {
            return vec![WindowTarget::Rail, WindowTarget::SelectNone, WindowTarget::List];
        }
        let mut stops = vec![WindowTarget::Rail, WindowTarget::Search];
        // The sort and the toggle lie under an open sheet.
        if state.sheet_key().is_none() {
            stops.extend([WindowTarget::Sort].into_iter().chain(state.shows_toggle().then_some(WindowTarget::Toggle)));
        }
        match state.empty() {
            Some(Empty::NoMatch) => stops.push(WindowTarget::ClearSearch),
            Some(Empty::Filter(_)) => stops.push(WindowTarget::ShowAll),
            Some(Empty::Nothing) => {}
            None => stops.push(WindowTarget::List),
        }
        stops
    }

    /// Tab or Shift+Tab: the next stop round the window.
    fn modules_move_focus(&mut self, forward: bool) -> SettingsOutcome {
        let stops = self.modules_stops();
        let at = stops.iter().position(|stop| self.modules_focus() == Some(*stop));
        let next = match (at, forward) {
            (Some(at), true) => (at + 1) % stops.len(),
            (Some(at), false) => (at + stops.len() - 1) % stops.len(),
            (None, true) => 0,
            (None, false) => stops.len() - 1,
        };
        self.modules_take_focus(stops[next])
    }

    /// Give `stop` the focus; the search is taken with its text selected, and
    /// the list with its first row under the cursor.
    fn modules_take_focus(&mut self, stop: WindowTarget) -> SettingsOutcome {
        self.focus = Some(Target::ModulesHistory(stop));
        self.caret = None;
        match stop {
            WindowTarget::Search => {
                self.modules_search_edit(TextEdit::select_all);
            }
            WindowTarget::List => return self.modules_enter_list(),
            _ => {}
        }
        SettingsOutcome::redraw(true)
    }

    /// Edit the search with `apply`; the rows follow what it holds.
    pub(super) fn modules_search_edit(&mut self, apply: impl FnOnce(&mut TextEdit) -> bool) -> SettingsOutcome {
        let changed = self.modules.as_mut().is_some_and(|state| state.edit_search(apply));
        if changed {
            self.caret_generation += 1;
        }
        SettingsOutcome::redraw(changed)
    }

}
