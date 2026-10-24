//! The field being typed in under the keys and the pointer: typing and
//! pasting (the account's name stops at the alias's length, as Start's field
//! does), the keys every field shares, Copy and Cut handing their text to the
//! application and Paste asking it for the clipboard's, and a press on the
//! field's text placing the caret, a drag selecting, a double press taking a
//! word. The pointer takes the text cursor over every field a press lands in.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::outcome::{SettingsAction, SettingsOutcome};
use super::rows::RowId;
use super::target::Target;
use crate::config::ALIAS_CAP;
use crate::render::LogicalPoint;
use crate::ui::controls::{ClipboardWish, TextCommand, first_line, pasted_line};

impl SettingsView {
    /// A character typed into the field.
    pub(super) fn type_into_field(&mut self, character: char) -> SettingsOutcome {
        self.insert_into_field(&character.to_string())
    }

    fn insert_into_field(&mut self, typed: &str) -> SettingsOutcome {
        match self.field.as_ref().is_some_and(|field| field.row == Some(RowId::AccountName)) {
            true => self.edit_field(|edit| edit.insert_within(typed, ALIAS_CAP)),
            false => self.edit_field(|edit| edit.insert(typed)),
        }
    }

    /// The clipboard's text, read for the field being typed in: the
    /// account's name keeps its first line, any other field takes its lines
    /// joined by spaces.
    pub fn paste(&mut self, text: &str) -> SettingsOutcome {
        match self.field.as_ref().map(|field| field.row) {
            Some(Some(RowId::AccountName)) => self.insert_into_field(first_line(text)),
            Some(_) => self.insert_into_field(&pasted_line(text)),
            None => SettingsOutcome::unchanged(),
        }
    }

    /// A key's command for the field being typed in.
    pub(super) fn field_command(&mut self, command: TextCommand) -> SettingsOutcome {
        let mut wish = ClipboardWish::None;
        let mut outcome = self.edit_field(|edit| {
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

    /// Whether `point` rests on a field that takes typing (the search, a
    /// row's text field, an editor's), where a press would land in it.
    pub fn takes_text_at(&self, point: LogicalPoint) -> bool {
        matches!(self.hit_at(point), Some(Target::Search | Target::Field(_)))
    }

    /// A press at `position` on the text of the field being typed in; `None`
    /// when it is not there.
    pub(super) fn field_press(&mut self, position: LogicalPoint, shift: bool, now: Instant) -> Option<SettingsOutcome> {
        let on_field = matches!(self.hit_at(position), Some(Target::Search | Target::Field(_)));
        let layout = self.caret.as_ref().map(|shown| &shown.layout)?;
        if !on_field || !layout.bounds.contains(position) {
            return None;
        }
        let field = self.field.as_mut()?;
        let changed = self.text_pointer.press(&mut field.edit, Some(layout), position, shift, now);
        if changed {
            self.caret_generation += 1;
        }
        Some(SettingsOutcome::redraw(changed))
    }

    /// The pointer moved while a press selects in the field.
    pub(super) fn field_drag(&mut self, position: LogicalPoint) -> Option<SettingsOutcome> {
        if !self.text_pointer.is_dragging() {
            return None;
        }
        let layout = self.caret.as_ref().map(|shown| &shown.layout);
        let changed = match self.field.as_mut() {
            Some(field) => self.text_pointer.drag(&mut field.edit, layout, position),
            None => false,
        };
        if changed {
            self.caret_generation += 1;
        }
        Some(SettingsOutcome::redraw(changed))
    }
}
