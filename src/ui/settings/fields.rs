//! The text fields: the search, a thickness of its own, the custom accent.
//! Typing writes nothing; Enter, or the focus leaving the field (the window
//! closing included), applies it, and Esc puts back what the field held when
//! it took the focus. A value the field cannot take is refused under its row
//! and changes nothing: a thickness outside 16 to 256, an accent text on it
//! would not read.

// -- Crate Imports --
use super::copy;
use super::outcome::SettingsOutcome;
use super::rows::RowId;
use super::search::search_rows;
use super::target::Target;
use super::values::{choice_step, custom_thickness};
use super::SettingsView;
use crate::config::{AccentSeed, Edit};
use crate::render::theme::{AccentRefusalKind, Rgb8, accent_verdict};
use crate::ui::controls::TextEdit;
use crate::ui::copy::Phrase;

/// A text field with the focus: the search, or a row's.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct FieldEdit {
    /// The row it belongs to; `None` for the search.
    pub(in crate::ui) row: Option<RowId>,
    pub(in crate::ui) edit: TextEdit,
}

impl SettingsView {
    /// Give a field the focus: the search keeps its text; a row's field takes
    /// the value it shows, all of it selected.
    pub(in crate::ui) fn begin_field(&mut self, row: Option<RowId>) -> SettingsOutcome {
        if self.field.as_ref().is_some_and(|field| field.row == row) {
            return SettingsOutcome::unchanged();
        }
        let applied = self.leave_field();
        let edit = match row {
            None => self.search.clone(),
            Some(RowId::Thickness) => TextEdit::with_text(
                &custom_thickness(&self.model)
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
            ),
            Some(row) if super::editor::is_editor_row(row) => {
                TextEdit::with_text(&super::editor::editor_text(&self.model.editor, row))
            }
            Some(_) => TextEdit::with_text(&self.custom_accent_text()),
        };
        self.field = Some(FieldEdit { row, edit });
        self.focus = Some(match row {
            None => Target::Search,
            Some(row) => Target::Field(row),
        });
        self.caret_generation += 1;
        applied.unwrap_or_else(|| SettingsOutcome::redraw(true))
    }

    /// Leave the field being typed in, applying what it holds. Returns the
    /// change that makes, if any.
    pub(in crate::ui) fn leave_field(&mut self) -> Option<SettingsOutcome> {
        let field = self.field.take()?;
        let row = field.row?;
        self.apply_field(row, field.edit.text())
    }

    /// Put a row's field back as it was and leave it.
    pub(in crate::ui) fn cancel_field(&mut self) -> SettingsOutcome {
        if let Some(field) = self.field.take() {
            if field
                .row
                .is_some_and(|row| self.note.as_ref().is_some_and(|(noted, _)| *noted == row))
            {
                self.note = None;
            }
        }
        SettingsOutcome::redraw(true)
    }

    /// The change a row's field makes with `text`, or its refusal.
    fn apply_field(&mut self, row: RowId, text: &str) -> Option<SettingsOutcome> {
        self.note = self.note.take().filter(|(noted, _)| *noted != row);
        if super::editor::is_editor_row(row) {
            return self.apply_editor_field(row, text);
        }
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        match row {
            RowId::Thickness => {
                let shown = custom_thickness(&self.model).map(|value| value.to_string());
                if shown.as_deref() == Some(text) {
                    return None;
                }
                match text.parse::<u32>() {
                    Ok(value) if (16..=256).contains(&value) => Some(self.commit_edits(
                        (
                            vec![Edit::Thickness(value)],
                            choice_step(copy::THICKNESS_STEP).with("choice", value.to_string()),
                        ),
                        Some(RowId::Thickness),
                    )),
                    _ => {
                        self.note = Some((row, Phrase::new(copy::THICKNESS_OUT_OF_RANGE)));
                        Some(SettingsOutcome::redraw(true))
                    }
                }
            }
            _ => {
                if text.eq_ignore_ascii_case(&self.custom_accent_text()) {
                    return None;
                }
                let refusal = match AccentSeed::parse_custom(text) {
                    Some(seed @ AccentSeed::Custom { red, green, blue }) => {
                        match accent_verdict(Rgb8::new(red, green, blue)) {
                            Ok(()) => {
                                let edit = Edit::Accent(seed);
                                let label = choice_step(copy::ACCENT_STEP)
                                    .with("choice", seed.canonical_text());
                                return Some(
                                    self.commit_edits((vec![edit], label), Some(RowId::Accent)),
                                );
                            }
                            Err(AccentRefusalKind::TooDark) => copy::ACCENT_TOO_DARK,
                            Err(AccentRefusalKind::NoReadableText) => copy::ACCENT_UNREADABLE,
                            Err(AccentRefusalKind::TooCloseToAlert) => copy::ACCENT_NEAR_ALERT,
                        }
                    }
                    _ => copy::ACCENT_NOT_A_COLOUR,
                };
                self.note = Some((row, Phrase::new(refusal)));
                Some(SettingsOutcome::redraw(true))
            }
        }
    }

    /// Apply the field being typed in before the window closes.
    pub fn apply_typing(&mut self) -> Option<SettingsOutcome> {
        self.leave_field()
    }

    /// The field being typed in, to edit.
    pub(in crate::ui) fn edit_field(
        &mut self,
        change: impl FnOnce(&mut TextEdit) -> bool,
    ) -> SettingsOutcome {
        let Some(field) = self.field.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        let changed = change(&mut field.edit);
        self.caret_generation += 1;
        if let Some(row) = field.row {
            super::editor::follow_typing(&mut self.model.editor, row, field.edit.text());
        }
        if field.row.is_none() && changed {
            self.search = field.edit.clone();
            self.search_hits = search_rows(self.search.text(), self.catalog);
            self.scroll = 0.0;
            self.confirm = None;
        }
        SettingsOutcome::redraw(true)
    }
}
