//! The keyboard and the pointer in the history window. Tab walks the rail,
//! the search, the sort and the list (or the button of an empty list); typing
//! anywhere goes to the search, and Ctrl+F takes it with its text selected.
//! In the rail Up and Down step the filters; in the list they move the row
//! the keys act on, Home, End, Page Up and Page Down go further, Enter does
//! the row's main act and Ctrl+C copies it; Down in the search goes to the
//! list, and Up from the first row comes back. Esc empties the search before
//! it closes the window. The pointer beyond a click is in
//! `module_history_pointer`.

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
    /// except Space, which presses the button with the focus.
    fn modules_character(&mut self, character: char) -> SettingsOutcome {
        let focus = self.modules_focus();
        if focus == Some(WindowTarget::Search) {
            return self.modules_search_edit(|edit| edit.insert(&character.to_string()));
        }
        if character == ' ' {
            return match focus {
                Some(target @ (WindowTarget::Sort | WindowTarget::ClearSearch | WindowTarget::ShowAll)) => {
                    self.modules_activate(target)
                }
                _ => SettingsOutcome::unchanged(),
            };
        }
        if character.is_control() {
            return SettingsOutcome::unchanged();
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
            Some(target @ (WindowTarget::Sort | WindowTarget::ClearSearch | WindowTarget::ShowAll)) => match key {
                StartKey::Enter if !repeat => self.modules_activate(target),
                _ => SettingsOutcome::unchanged(),
            },
            _ => self.modules_list_key(key, repeat),
        }
    }

    /// Esc: empty the search when it holds text, else close the window.
    fn modules_escape(&mut self) -> SettingsOutcome {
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
        let moved = match key {
            StartKey::Up if state.cursor_on_first() => return self.modules_take_focus(WindowTarget::Search),
            StartKey::Down => state.step_cursor(1, viewport),
            StartKey::Up => state.step_cursor(-1, viewport),
            StartKey::PageDown => state.step_cursor(page, viewport),
            StartKey::PageUp => state.step_cursor(-page, viewport),
            StartKey::Home => state.cursor_end(false, viewport),
            StartKey::End => state.cursor_end(true, viewport),
            StartKey::Enter | StartKey::Copy if repeat => return SettingsOutcome::unchanged(),
            StartKey::Enter => {
                let primary = state.cursor_row().and_then(|item| Some((item.row.key, item.row.primary?)));
                return match primary.filter(|(_, primary)| primary.enabled) {
                    Some((key, primary)) => self.modules_do(key, primary.act),
                    None => SettingsOutcome::unchanged(),
                };
            }
            StartKey::Copy => {
                let copy = state.cursor_row().and_then(|item| {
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

    /// The stops of Tab: the rail, the search, the sort, then the list or,
    /// when it is empty, the button that fills it again.
    pub(super) fn modules_stops(&self) -> Vec<WindowTarget> {
        let mut stops = vec![WindowTarget::Rail, WindowTarget::Search, WindowTarget::Sort];
        match self.modules.as_ref().map(HistoryWindowState::empty) {
            Some(Some(Empty::NoMatch)) => stops.push(WindowTarget::ClearSearch),
            Some(Some(Empty::Filter(_))) => stops.push(WindowTarget::ShowAll),
            Some(Some(Empty::Nothing)) => {}
            _ => stops.push(WindowTarget::List),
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
