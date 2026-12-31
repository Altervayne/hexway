//! The keyboard in the settings window. A field's open menu takes every key; a
//! field being typed in takes the text keys first, and Shift+F10 or the menu
//! key open its menu. Otherwise Tab and Shift+Tab move the focus, Enter and
//! Space activate it, the arrows walk the rail (Right and Left open and close
//! the modules' list there), a choice's options, the results and the side
//! panel's list (Alt moves a line, Delete removes it, Right and Left open and
//! close a cascade of its "+ Add"), Alt+Left and Alt+Right go Back and Forward,
//! Ctrl+F and F3 go to the search, and Ctrl+Z and Ctrl+Y walk the history; in
//! the editor window, which has no search, Up and Down walk the step rows (Alt
//! moves the step) and Delete removes the one focused. Esc cancels the
//! innermost thing open and never closes the window or navigates. The converter
//! window, the history window and an update's notes answer their own keys.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::band_tools::BandTool;
use super::outcome::{SettingsAction, SettingsOutcome};
use super::rows::{RowId, spec_of};
use super::target::Target;
use crate::ui::controls::text_command;
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

impl SettingsView {
    /// Fold one key in.
    pub fn on_key(&mut self, event: StartKeyEvent, now: Instant) -> SettingsOutcome {
        if self.is_converter() {
            return self.converter_key(event, now);
        }
        if self.is_update_window() {
            return self.update_key(event);
        }
        if self.is_modules_history() {
            return self.modules_key(event);
        }
        self.fresh = false;
        self.beyond.forget_answers();
        let held = matches!(event, StartKeyEvent::Character(_)) && self.typing_held();
        if self.field.is_none() {
            self.text_menu = None;
        }
        if self.text_menu.is_some() {
            return match event {
                StartKeyEvent::Pressed { key, .. } => self.text_menu_key(key),
                _ => SettingsOutcome::unchanged(),
            };
        }
        if self.field.is_some() {
            if let Some(outcome) = self.field_key(event) {
                return outcome;
            }
        }
        match event {
            StartKeyEvent::Character(' ') => match self.focus {
                // A held Space acts once on what adds and takes out.
                Some(Target::Ring(_)) if held => SettingsOutcome::unchanged(),
                Some(target) => self.activate(target, now),
                None => SettingsOutcome::unchanged(),
            },
            StartKeyEvent::Character(character) if self.ring_types() => self.ring_typed(character),
            StartKeyEvent::Character(character) if self.focus == Some(Target::Search) => {
                self.begin_field(None);
                self.type_into_field(character)
            }
            StartKeyEvent::Released(StartKey::Enter) => match self.confirm.as_mut() {
                Some((_, arming)) => SettingsOutcome::redraw(arming.enter_released()),
                None => SettingsOutcome::unchanged(),
            },
            StartKeyEvent::Pressed {
                key,
                modifiers,
                repeat,
            } => {
                self.focus_visible = true;
                self.command_key(key, modifiers, repeat, now)
            }
            _ => SettingsOutcome::unchanged(),
        }
    }

    /// A key for the field being typed in, or `None` to leave it to the rest.
    fn field_key(&mut self, event: StartKeyEvent) -> Option<SettingsOutcome> {
        if let Some(outcome) = self.ring_name_key(event) {
            return Some(outcome);
        }
        let searching = self.field.as_ref().is_some_and(|field| field.row.is_none());
        Some(match event {
            StartKeyEvent::Character(character) => self.type_into_field(character),
            // Alt with an arrow is Back or Forward, which apply the field first.
            StartKeyEvent::Pressed { modifiers, .. } if modifiers.alt => return None,
            StartKeyEvent::Pressed { key, modifiers, .. } => match key {
                StartKey::Escape if searching && !self.search.is_empty() => {
                    let outcome = self.edit_field(|edit| edit.clear());
                    self.search_hits.clear();
                    outcome
                }
                StartKey::Escape if searching => {
                    self.field = None;
                    SettingsOutcome::redraw(true)
                }
                StartKey::Escape | StartKey::Undo if !searching => self.cancel_field(),
                // A field's Ctrl+Z and Ctrl+Y are the field's, never the
                // history's: the shared field keys take them.
                StartKey::Enter if searching => {
                    if self.search_hits.is_empty() {
                        return Some(SettingsOutcome::unchanged());
                    }
                    self.field = None;
                    self.activate(Target::Result(0), Instant::now())
                }
                StartKey::Down if searching && !self.search_hits.is_empty() => {
                    self.field = None;
                    self.focus = Some(Target::Result(0));
                    SettingsOutcome::redraw(true)
                }
                StartKey::Enter | StartKey::Tab => {
                    let applied = self.leave_field();
                    applied.unwrap_or_else(|| SettingsOutcome::redraw(true))
                }
                StartKey::ContextMenu => self.open_text_menu_by_key(),
                _ => self.field_command(text_command(key, modifiers)?),
            },
            StartKeyEvent::Released(_) => return None,
        })
    }

    fn command_key(
        &mut self,
        key: StartKey,
        modifiers: StartModifiers,
        repeat: bool,
        now: Instant,
    ) -> SettingsOutcome {
        // Shift+Enter on a colour of the history window sets the colour it is
        // set against, as Shift+click does.
        self.note_press_shift(modifiers.shift);
        if let Some(outcome) = self.ring_key(key, modifiers, repeat) {
            return outcome;
        }
        match key {
            StartKey::Find => self.begin_field(None),
            StartKey::Rename => self.rename_focused_member(),
            StartKey::Undo if !self.is_colour_history() => SettingsOutcome::action(SettingsAction::Undo),
            StartKey::Redo if !self.is_colour_history() => SettingsOutcome::action(SettingsAction::Redo),
            StartKey::Tab => self.move_focus(!modifiers.shift),
            StartKey::Escape => self.escape(),
            StartKey::Delete => match self.focus {
                Some(Target::BandRow(line)) => self.use_band_tool(line, BandTool::Remove),
                _ => self.step_row_command(false),
            },
            StartKey::Enter if !repeat => match self.focus {
                Some(target @ Target::ConfirmYes(_)) => self.activate(target, now),
                Some(target) => {
                    let outcome = self.activate(target, now);
                    if let Some((_, arming)) = self.confirm.as_mut() {
                        arming.enter_pressed(now);
                    }
                    outcome
                }
                None => SettingsOutcome::unchanged(),
            },
            StartKey::Left if modifiers.alt => self.go_back(),
            StartKey::Right if modifiers.alt => self.go_forward(),
            StartKey::Up | StartKey::Down => self.vertical_key(key == StartKey::Down, modifiers),
            StartKey::Left | StartKey::Right => self.horizontal_key(key == StartKey::Right, now),
            StartKey::PageUp | StartKey::PageDown => {
                let page = self.regions().viewport.height() - 40.0;
                let step = if key == StartKey::PageDown { page } else { -page };
                self.scroll = (self.scroll + step).clamp(0.0, self.scroll_limit()).round();
                SettingsOutcome::redraw(true)
            }
            _ => SettingsOutcome::unchanged(),
        }
    }

    /// Esc: close the side panel list's cascade or menu, the confirm, the open sheet, or clear the
    /// search, the innermost first.
    fn escape(&mut self) -> SettingsOutcome {
        if self.history_escape() {
            return SettingsOutcome::redraw(true);
        }
        if self.status.as_ref().is_some_and(|status| status.guard.is_some()) {
            return SettingsOutcome::action(SettingsAction::RevertChange);
        }
        if self.record_open().is_some() {
            return self.record_escape();
        }
        if let Some(cascade) = self.band.cascade {
            self.band.cascade = None;
            self.focus = Some(Target::BandCascade(cascade));
        } else if self.band.menu {
            self.close_band_menu();
            self.focus = Some(Target::BandAdd);
        } else if let Some((row, _)) = self.confirm.take() {
            self.focus = Some(Target::Button(row));
        } else if let Some(owner) = self.shown_sheet() {
            self.sheet = None;
            self.focus = Some(Target::Info(owner));
        } else if !self.search.is_empty() {
            self.search = Default::default();
            self.search_hits.clear();
            self.focus = Some(Target::Search);
        } else {
            return SettingsOutcome::unchanged();
        }
        SettingsOutcome::redraw(true)
    }

    /// Up or Down: the rail's pages, the results, a line of the side panel's
    /// list (Alt moves it).
    fn vertical_key(&mut self, down: bool, modifiers: StartModifiers) -> SettingsOutcome {
        if let Some(Target::Segment(RowId::AccountLayout, index)) = self.focus {
            if let Some(outcome) = self.account_layout_arrow(index, down) {
                return outcome;
            }
        }
        if let Some(Target::Segment(row, index)) = self.focus.filter(|_| self.focus_on_pictures()) {
            if let Some(outcome) = self.picture_above_or_below((row, index), down, Instant::now()) {
                return outcome;
            }
        }
        match self.focus {
            Some(Target::StepRow(index)) => self.step_row_key(index, down, modifiers.alt),
            Some(Target::MapScreen(_)) => self.map_arrow(down),
            Some(Target::Nav(_) | Target::Fold(_)) => self.walk_rail(down),
            Some(Target::Result(index)) => {
                let next = if down {
                    (index + 1).min(self.search_hits.len().saturating_sub(1))
                } else if index == 0 {
                    return self.begin_field(None);
                } else {
                    index - 1
                };
                self.focus = Some(Target::Result(next));
                SettingsOutcome::redraw(true)
            }
            Some(Target::BandRow(index)) if modifiers.alt => {
                self.use_band_tool(index, if down { BandTool::Down } else { BandTool::Up })
            }
            Some(Target::BandRow(index)) => {
                let count = self.model.band.len();
                let next = if down {
                    (index + 1).min(count.saturating_sub(1))
                } else {
                    index.saturating_sub(1)
                };
                self.focus = Some(Target::BandRow(next));
                SettingsOutcome::redraw(true)
            }
            _ => {
                let step = if down { 40.0 } else { -40.0 };
                self.scroll = (self.scroll + step).clamp(0.0, self.scroll_limit()).round();
                SettingsOutcome::redraw(true)
            }
        }
    }

    /// Left or Right: the option beside the chosen one, applied at once.
    fn horizontal_key(&mut self, right: bool, now: Instant) -> SettingsOutcome {
        match self.focus {
            Some(Target::MapScreen(_)) => return self.map_arrow(right),
            Some(Target::Nav(_) | Target::Fold(_)) => return self.rail_side_key(right),
            Some(Target::BandCascade(cascade)) if right && self.band.cascade != Some(cascade) => {
                return self.toggle_band_cascade(cascade);
            }
            Some(target) if !right && self.cascade_of(target).is_some() => return self.escape(),
            Some(Target::Segment(row, at)) if self.holds_toggles(row) => return self.walk_toggles((row, at), right),
            _ => {}
        }
        let Some(Target::Segment(row, index)) = self.focus else {
            return SettingsOutcome::unchanged();
        };
        if spec_of(row).is_some_and(|spec| spec.control.is_pictures()) {
            return self.picture_beside((row, index), right, now);
        }
        let of_row = |target: &Target| matches!(target, Target::Segment(candidate, _) if *candidate == row);
        let count = self.hits.iter().filter(|(_, target)| of_row(target)).count();
        let chosen = self.chosen(row);
        let next = match chosen {
            Some(current) if right => (current + 1).min(count.saturating_sub(1)),
            Some(current) => current.saturating_sub(1),
            // None is chosen: Right starts at the first, Left has none before.
            None if right && count > 0 => 0,
            None => return SettingsOutcome::unchanged(),
        };
        // The choice that opens a field is taken by Enter, not by passing it.
        if chosen == Some(next) || row == RowId::Thickness && next == 3 || row == RowId::Countdown && next == 4 {
            return SettingsOutcome::unchanged();
        }
        self.focus = Some(Target::Segment(row, next));
        self.activate(Target::Segment(row, next), now)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::BarStyle;
    use crate::ui::settings::outcome::SettingsAction;
    use crate::ui::settings::target::Target;
    use crate::ui::settings::{SettingsView, test_model};
    use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};
    use std::time::Instant;

    fn press(key: StartKey, control: bool) -> StartKeyEvent {
        StartKeyEvent::Pressed {
            key,
            modifiers: StartModifiers {
                control,
                ..StartModifiers::default()
            },
            repeat: false,
        }
    }

    #[test]
    fn ctrl_z_in_the_search_undoes_the_typing_and_never_the_history() {
        let mut view = SettingsView::new(
            test_model::model(),
            BarStyle::Premium,
            crate::locale::Catalog::english(),
        );
        let now = Instant::now();
        view.activate(Target::Search, now);
        view.on_key(StartKeyEvent::Character('x'), now);
        let undone = view.on_key(press(StartKey::Undo, true), now);
        assert_eq!(undone.action, SettingsAction::None);
        assert_eq!(view.search.text(), "");
        let redone = view.on_key(press(StartKey::Redo, true), now);
        assert_eq!(redone.action, SettingsAction::None);
        let outside = SettingsView::new(
            test_model::model(),
            BarStyle::Premium,
            crate::locale::Catalog::english(),
        )
        .on_key(press(StartKey::Undo, true), now);
        assert_eq!(outside.action, SettingsAction::Undo);
    }
}
