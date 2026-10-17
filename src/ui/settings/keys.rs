//! The keyboard in the settings window. A field being typed in takes the
//! text keys first. Otherwise Tab and Shift+Tab move the focus, Enter and
//! Space activate it, the arrows walk the rail, a choice's options, the
//! results and the band (Alt moves a chip), Alt+Left and Alt+Right go Back
//! and Forward, Ctrl+F and F3 go to the search, and Ctrl+Z and Ctrl+Y walk
//! the history. Esc cancels the innermost thing open and never closes the
//! window or navigates.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::band_list::moved;
use super::copy;
use super::outcome::{SettingsAction, SettingsOutcome};
use super::rows::RowId;
use super::target::Target;
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

impl SettingsView {
    /// Fold one key in.
    pub fn on_key(&mut self, event: StartKeyEvent, now: Instant) -> SettingsOutcome {
        self.fresh = false;
        if self.field.is_some() {
            if let Some(outcome) = self.field_key(event) {
                return outcome;
            }
        }
        match event {
            StartKeyEvent::Character(' ') => match self.focus {
                Some(target) => self.activate(target, now),
                None => SettingsOutcome::unchanged(),
            },
            StartKeyEvent::Character(character) if self.focus == Some(Target::Search) => {
                self.begin_field(None);
                self.edit_field(|edit| edit.insert(&character.to_string()))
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
        let searching = self.field.as_ref().is_some_and(|field| field.row.is_none());
        Some(match event {
            StartKeyEvent::Character(character) => {
                self.edit_field(|edit| edit.insert(&character.to_string()))
            }
            // Alt with an arrow is Back or Forward, which apply the field first.
            StartKeyEvent::Pressed { modifiers, .. } if modifiers.alt => return None,
            StartKeyEvent::Pressed { key, .. } => match key {
                StartKey::Backspace => self.edit_field(|edit| edit.backspace()),
                StartKey::Delete => self.edit_field(|edit| edit.delete()),
                StartKey::Left => self.edit_field(|edit| edit.move_caret(-1)),
                StartKey::Right => self.edit_field(|edit| edit.move_caret(1)),
                StartKey::Home => self.edit_field(|edit| edit.caret_to_start()),
                StartKey::End => self.edit_field(|edit| edit.caret_to_end()),
                StartKey::SelectAll => self.edit_field(|edit| edit.select_all()),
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
                // A field's Ctrl+Z and Ctrl+Y are the field's, never the history's.
                StartKey::Undo => self.edit_field(|edit| edit.undo()),
                StartKey::Redo => SettingsOutcome::unchanged(),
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
                _ => return None,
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
        match key {
            StartKey::Find => self.begin_field(None),
            StartKey::Undo => SettingsOutcome::action(SettingsAction::Undo),
            StartKey::Redo => SettingsOutcome::action(SettingsAction::Redo),
            StartKey::Tab => self.move_focus(!modifiers.shift),
            StartKey::Escape => self.escape(),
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
                let step = if key == StartKey::PageDown {
                    page
                } else {
                    -page
                };
                self.scroll = (self.scroll + step).clamp(0.0, self.scroll_limit()).round();
                SettingsOutcome::redraw(true)
            }
            _ => SettingsOutcome::unchanged(),
        }
    }

    /// Esc: close the band's menu, the confirm, the open sheet, or clear the
    /// search, the innermost first.
    fn escape(&mut self) -> SettingsOutcome {
        if self.status.as_ref().is_some_and(|status| status.guard.is_some()) {
            return SettingsOutcome::action(SettingsAction::RevertChange);
        }
        if self.band_menu {
            self.band_menu = false;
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

    /// Up or Down: the rail's pages, the results, a chip of the band (Alt
    /// moves it).
    fn vertical_key(&mut self, down: bool, modifiers: StartModifiers) -> SettingsOutcome {
        match self.focus {
            Some(Target::MapScreen(_)) => self.map_arrow(down),
            Some(Target::Nav(_)) => self.walk_rail(down),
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
            Some(Target::BandRow(index)) if modifiers.alt && !self.band_locked() => {
                let to = if down {
                    index + 1
                } else {
                    index.wrapping_sub(1)
                };
                let chip = self.model.band.get(index).cloned();
                match moved(&self.band_entries(), index, to) {
                    Some(band) => {
                        self.focus = Some(Target::BandRow(to));
                        self.commit_edits(
                            Self::band_edit(band, copy::STEP_BAND_MOVED, chip.as_ref()),
                            None,
                        )
                    }
                    None => SettingsOutcome::unchanged(),
                }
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
        if let Some(Target::MapScreen(_)) = self.focus {
            return self.map_arrow(right);
        }
        let Some(Target::Segment(row, _)) = self.focus else {
            return SettingsOutcome::unchanged();
        };
        let count = self
            .hits
            .iter()
            .filter(
                |(_, target)| matches!(target, Target::Segment(candidate, _) if *candidate == row),
            )
            .count();
        let current = self.chosen(row).unwrap_or(0);
        let next = if right {
            (current + 1).min(count.saturating_sub(1))
        } else {
            current.saturating_sub(1)
        };
        if next == current || row == RowId::Thickness && next == 3 {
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
