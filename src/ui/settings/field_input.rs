//! The field being typed in under the keys and the pointer: typing and
//! pasting (the account's name stops at the alias's length, as Start's field
//! does, and a hive's name or a member's at 40 characters, as the bar's
//! field does), the keys every field shares, Copy and Cut handing their text to the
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
use crate::config::{ALIAS_CAP, LONGEST_HIVE_NAME};
use crate::render::LogicalPoint;
use crate::ui::controls::{ClipboardWish, TextCommand, first_line, pasted_line};

impl SettingsView {
    /// A character typed into the field.
    pub(super) fn type_into_field(&mut self, character: char) -> SettingsOutcome {
        self.insert_into_field(&character.to_string())
    }

    fn insert_into_field(&mut self, typed: &str) -> SettingsOutcome {
        match self.field.as_ref().and_then(|field| field_cap(field.row)) {
            Some(cap) => self.edit_field(|edit| edit.insert_within(typed, cap)),
            None => self.edit_field(|edit| edit.insert(typed)),
        }
    }

    /// The clipboard's text, read for the field being typed in: the
    /// account's name keeps its first line, any other field takes its lines
    /// joined by spaces.
    pub fn paste(&mut self, text: &str) -> SettingsOutcome {
        if self.is_converter() {
            return self.converter_paste(text);
        }
        if self.is_modules_history() {
            return self.modules_paste(text);
        }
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
        use crate::ui::converter::ConverterTarget;
        matches!(
            self.hit_at(point),
            Some(
                Target::Search
                    | Target::Field(_)
                    | Target::ModulesHistory(crate::ui::module_history::WindowTarget::Search)
                    | Target::Converter(
                        ConverterTarget::Field(_) | ConverterTarget::Search | ConverterTarget::Row(_) | ConverterTarget::Dpi
                    )
            )
        )
    }

    /// A press at `position` on the text of the field being typed in; `None`
    /// when it is not there.
    pub(super) fn field_press(&mut self, position: LogicalPoint, shift: bool, now: Instant) -> Option<SettingsOutcome> {
        if self.is_converter() {
            return self.converter_field_press(position, shift, now);
        }
        if self.is_modules_history() {
            return self.modules_field_press(position, shift, now);
        }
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
        if self.is_converter() {
            return self.converter_field_drag(position);
        }
        if self.is_modules_history() {
            return self.modules_field_drag(position);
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

/// The most characters the field of `row` takes: the account's name the
/// alias's length, a hive's name, a member's and a second ring's the hive
/// name's; any other
/// field no cap.
fn field_cap(row: Option<RowId>) -> Option<usize> {
    match row? {
        RowId::AccountName => Some(ALIAS_CAP),
        RowId::HiveName | RowId::HiveMember(_) | RowId::RingName => Some(LONGEST_HIVE_NAME),
        _ => None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::field_cap;
    use crate::config::{ALIAS_CAP, LONGEST_HIVE_NAME};
    use crate::ui::settings::rows::RowId;

    #[test]
    fn a_hive_s_name_and_a_member_s_take_forty_characters_as_the_bar_s_field_does() {
        assert_eq!(field_cap(Some(RowId::HiveName)), Some(LONGEST_HIVE_NAME));
        assert_eq!(field_cap(Some(RowId::HiveMember(2))), Some(LONGEST_HIVE_NAME), "a member's name too");
        assert_eq!(LONGEST_HIVE_NAME, 40);
        assert_eq!(field_cap(Some(RowId::AccountName)), Some(ALIAS_CAP));
        assert_eq!(field_cap(None), None);
    }
}
