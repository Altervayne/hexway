//! The keyboard and the pointer in the converter window. Its key table
//! decides Enter, Esc and Ctrl+Shift+S; Tab and Shift+Tab walk From's field
//! and unit, Swap, To's field and unit, then Copy while it has a result, each
//! field taken with its text selected. A field with the focus takes the
//! typing and the keys every field shares, Copy and Cut handing their text to
//! the application and Paste asking it for the clipboard's. Up and Down step
//! a unit button's unit; Space presses a button. A press on a field puts the
//! caret where it lands, a drag selects, a second press takes a word.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::capture::{ChordKey, ChordKeyEvent};
use super::outcome::{CaptionCommand, SettingsAction, SettingsOutcome};
use super::target::Target;
use crate::render::LogicalPoint;
use crate::ui::controls::{ClipboardWish, TextEdit, pasted_line, text_command};
use crate::ui::converter::{ConverterTarget, KeyCommand, Side, chord_command, key_command};
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

/// The focus stops in Tab order, Copy last.
const STOPS: [ConverterTarget; 6] = [
    ConverterTarget::Field(Side::From),
    ConverterTarget::Unit(Side::From),
    ConverterTarget::Swap,
    ConverterTarget::Field(Side::To),
    ConverterTarget::Unit(Side::To),
    ConverterTarget::Copy,
];

impl SettingsView {
    /// Fold one key in.
    pub(super) fn converter_key(&mut self, event: StartKeyEvent, now: Instant) -> SettingsOutcome {
        match event {
            StartKeyEvent::Character(character) => match (self.focus, self.converter_field()) {
                (_, Some(side)) => self.converter_edit(side, |edit| edit.insert(&character.to_string())),
                (Some(target), None) if character == ' ' => self.activate(target, now),
                _ => SettingsOutcome::unchanged(),
            },
            StartKeyEvent::Pressed { key, modifiers, repeat } => {
                self.focus_visible = true;
                self.converter_command(key, modifiers, repeat, now)
            }
            StartKeyEvent::Released(_) => SettingsOutcome::unchanged(),
        }
    }

    fn converter_command(&mut self, key: StartKey, modifiers: StartModifiers, repeat: bool, now: Instant) -> SettingsOutcome {
        let field = self.converter_field();
        match (key_command(key, modifiers), key) {
            (Some(KeyCommand::Copy), _) if repeat => SettingsOutcome::unchanged(),
            // Enter presses the button with the focus, and copies from a field.
            (Some(KeyCommand::Copy), _) => match self.focus {
                Some(target @ Target::Converter(ConverterTarget::Swap | ConverterTarget::Unit(_))) => self.activate(target, now),
                _ => self.activate(Target::Converter(ConverterTarget::Copy), now),
            },
            (Some(KeyCommand::Close), _) => SettingsOutcome::action(SettingsAction::Caption(CaptionCommand::Close)),
            (Some(KeyCommand::Swap), _) => self.activate(Target::Converter(ConverterTarget::Swap), now),
            (None, StartKey::Tab) => self.move_converter_focus(!modifiers.shift),
            (None, StartKey::Up | StartKey::Down) => match self.focus {
                Some(Target::Converter(ConverterTarget::Unit(side))) => {
                    let catalog = self.catalog;
                    let step = if key == StartKey::Down { 1 } else { -1 };
                    let stepped = self.converter.as_mut().is_some_and(|state| state.model.step_unit(side, step, catalog));
                    SettingsOutcome::redraw(stepped)
                }
                _ => SettingsOutcome::unchanged(),
            },
            (None, _) => match (field, text_command(key, modifiers)) {
                (Some(side), Some(command)) => {
                    let mut wish = ClipboardWish::None;
                    let mut outcome = self.converter_edit(side, |edit| {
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
                _ => SettingsOutcome::unchanged(),
            },
        }
    }

    /// A letter chord the shared keys have no word for: Ctrl+Shift+S swaps.
    pub(super) fn converter_chord(&mut self, event: ChordKeyEvent) -> SettingsOutcome {
        let ChordKey::Letter(letter) = event.key else {
            return SettingsOutcome::unchanged();
        };
        match chord_command(letter, event.control, event.alt, event.shift) {
            Some(KeyCommand::Swap) if !event.released => {
                self.activate(Target::Converter(ConverterTarget::Swap), Instant::now())
            }
            _ => SettingsOutcome::unchanged(),
        }
    }

    /// The clipboard's text, its lines joined by spaces, typed into the field
    /// with the focus.
    pub(super) fn converter_paste(&mut self, text: &str) -> SettingsOutcome {
        match self.converter_field() {
            Some(side) => self.converter_edit(side, |edit| edit.insert(&pasted_line(text))),
            None => SettingsOutcome::unchanged(),
        }
    }

    /// A press at `position`: on a field, the field takes the focus and the
    /// caret lands where the press did. `None` off the fields.
    pub(super) fn converter_field_press(&mut self, position: LogicalPoint, shift: bool, now: Instant) -> Option<SettingsOutcome> {
        let Some(Target::Converter(ConverterTarget::Field(side))) = self.hit_at(position) else {
            return None;
        };
        let target = Some(Target::Converter(ConverterTarget::Field(side)));
        if self.focus != target {
            self.focus = target;
            self.caret = None;
        }
        self.focus_visible = false;
        let catalog = self.catalog;
        let state = self.converter.as_mut()?;
        let layout = state.layout(side).cloned();
        let pointer = &mut self.text_pointer;
        state.model.edit(side, catalog, |edit| pointer.press(edit, layout.as_ref(), position, shift, now));
        self.caret_generation += 1;
        Some(SettingsOutcome::redraw(true))
    }

    /// The pointer moved while a press selects in the field with the focus.
    pub(super) fn converter_field_drag(&mut self, position: LogicalPoint) -> Option<SettingsOutcome> {
        let side = self.converter_field()?;
        let catalog = self.catalog;
        let state = self.converter.as_mut()?;
        let layout = state.layout(side).cloned();
        let pointer = &mut self.text_pointer;
        let changed = state.model.edit(side, catalog, |edit| pointer.drag(edit, layout.as_ref(), position));
        if changed {
            self.caret_generation += 1;
        }
        Some(SettingsOutcome::redraw(changed))
    }

    /// The field with the focus, if a field has it.
    fn converter_field(&self) -> Option<Side> {
        match self.focus {
            Some(Target::Converter(ConverterTarget::Field(side))) => Some(side),
            _ => None,
        }
    }

    /// Edit the field `side` with `apply`, the other following.
    fn converter_edit(&mut self, side: Side, apply: impl FnOnce(&mut TextEdit) -> bool) -> SettingsOutcome {
        let catalog = self.catalog;
        let changed = self.converter.as_mut().is_some_and(|state| state.model.edit(side, catalog, apply));
        if changed {
            self.caret_generation += 1;
        }
        SettingsOutcome::redraw(changed)
    }

    /// Tab or Shift+Tab: the next stop round the window, Copy only while it
    /// has a result; a field is taken with its text selected.
    fn move_converter_focus(&mut self, forward: bool) -> SettingsOutcome {
        let copies = self.converter.as_ref().is_some_and(|state| state.model.copy_text(self.catalog).is_some());
        let stops: Vec<ConverterTarget> = STOPS.into_iter().filter(|stop| copies || *stop != ConverterTarget::Copy).collect();
        let at = stops.iter().position(|stop| self.focus == Some(Target::Converter(*stop)));
        let next = match (at, forward) {
            (Some(at), true) => (at + 1) % stops.len(),
            (Some(at), false) => (at + stops.len() - 1) % stops.len(),
            (None, true) => 0,
            (None, false) => stops.len() - 1,
        };
        self.focus = Some(Target::Converter(stops[next]));
        self.caret = None;
        if let ConverterTarget::Field(side) = stops[next] {
            self.converter_edit(side, TextEdit::select_all);
        }
        SettingsOutcome::redraw(true)
    }
}
