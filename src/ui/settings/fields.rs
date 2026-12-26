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
use super::target::Target;
use super::values::{choice_step, custom_thickness};
use super::SettingsView;
use crate::config::{AccentSeed, Edit};
use crate::render::theme::{AccentRefusalKind, Rgb8};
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
        // The editor window has no search.
        let searching_record = row.is_none() && self.page == super::pages::Page::Record;
        if searching_record || self.field.as_ref().is_some_and(|field| field.row == row) {
            return SettingsOutcome::unchanged();
        }
        let applied = self.leave_field();
        // A search replaces the page, and the sheet open on it with it.
        if row.is_none() {
            self.sheet = None;
        }
        let typed = row.and_then(|row| self.typed_text(row)).map(str::to_owned);
        let edit = match row {
            _ if typed.is_some() => TextEdit::with_text(&typed.unwrap_or_default()),
            None => self.search.clone(),
            Some(RowId::WorldPlace) => TextEdit::default(),
            Some(RowId::Countdown) => TextEdit::with_text(&self.countdown_text()),
            Some(RowId::Thickness) => TextEdit::with_text(
                &custom_thickness(&self.model)
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
            ),
            // A routine not written yet starts from what it is called until then.
            Some(RowId::Editor(super::editor::EditorRow::Name)) if self.model.editor.view.selected.is_none() => {
                TextEdit::with_text(&super::editor::record_name(&self.model.editor, self.catalog))
            }
            Some(row) if super::editor::is_editor_row(row) => {
                TextEdit::with_text(&super::editor::editor_text(&self.model.editor, row))
            }
            Some(row) if self.colours_field_text(row).is_some() => {
                TextEdit::with_text(&self.colours_field_text(row).unwrap_or_default())
            }
            Some(RowId::RingName) => TextEdit::with_text(&self.ring_name_text()),
            Some(RowId::ShortcutSearch) => TextEdit::with_text(&self.model.shortcuts.view.query),
            Some(RowId::LeaveWinKeyTo) => TextEdit::with_text(&self.leave_win_key_to_text()),
            Some(RowId::AccountName) => TextEdit::with_text(&self.alias_text()),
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
        let applied = self.apply_field(row, field.edit.text());
        let refused = self.note.as_ref().is_some_and(|(noted, _)| *noted == row);
        if refused && is_colour_field(row) {
            self.colours.typed = Some((row, field.edit.text().to_owned()));
        } else if self.colours.typed.as_ref().is_some_and(|(typed, _)| *typed == row) {
            self.colours.typed = None;
        }
        applied
    }

    /// What the colour field of `row` held when it was refused, while the
    /// refusal stands.
    pub(in crate::ui) fn typed_text(&self, row: RowId) -> Option<&str> {
        let refused = self.note.as_ref().is_some_and(|(noted, _)| *noted == row);
        self.colours
            .typed
            .as_ref()
            .filter(|(typed, _)| refused && *typed == row)
            .map(|(_, text)| text.as_str())
    }

    /// Put a row's field back as it was and leave it.
    pub(in crate::ui) fn cancel_field(&mut self) -> SettingsOutcome {
        if let Some(field) = self.field.take() {
            if field.row == Some(RowId::Countdown) {
                self.close_countdown_field();
            }
            // A step half made, with nothing kept from it, goes with its field.
            if field.row == Some(RowId::Editor(super::editor::EditorRow::Draft)) {
                self.drop_draft();
            }
            if matches!(field.row, Some(RowId::HiveMember(_))) {
                self.model.editor.view.renaming = None;
            }
            if field
                .row
                .is_some_and(|row| self.note.as_ref().is_some_and(|(noted, _)| *noted == row))
            {
                self.note = None;
                self.colours.typed = None;
            }
        }
        SettingsOutcome::redraw(true)
    }

    /// The change a row's field makes with `text`, or its refusal.
    pub(super) fn apply_field(&mut self, row: RowId, text: &str) -> Option<SettingsOutcome> {
        self.note = self.note.take().filter(|(noted, _)| *noted != row);
        if super::editor::is_editor_row(row) {
            return self.apply_editor_field(row, text);
        }
        if let Some(outcome) = self.apply_colours_field(row, text) {
            return outcome;
        }
        if row == RowId::WorldPlace {
            return self.apply_place_field(text);
        }
        if row == RowId::LeaveWinKeyTo {
            return self.apply_leave_win_key_to(text);
        }
        if row == RowId::ShortcutSearch {
            return self.apply_shortcut_search(text);
        }
        if row == RowId::RingName {
            return self.keep_ring_name(text);
        }
        if row == RowId::AccountName {
            return self.apply_account_name(text);
        }
        if row == RowId::Countdown {
            return self.apply_countdown_field(text);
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
                        let colour = Rgb8::new(red, green, blue);
                        self.colours.remedy =
                            super::colours::accent_remedy(RowId::CustomAccent, colour, (&self.model.colours, &self.colours.drawn));
                        match self.model.colours.accent_verdict(&self.colours.drawn, colour) {
                            Ok(()) => {
                                let edit = Edit::Accent(seed);
                                let label = choice_step(copy::ACCENT_STEP)
                                    .with("choice", seed.canonical_text());
                                return Some(
                                    self.commit_edits((vec![edit], label), Some(RowId::Accent)),
                                );
                            }
                            Err(AccentRefusalKind::TooFaint) => copy::ACCENT_TOO_DARK,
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

    /// The text the "leave the Windows key to" field shows and starts from:
    /// the programs the key is left to, or `none`.
    pub(in crate::ui) fn leave_win_key_to_text(&self) -> String {
        let exclusions = &self.model.settings.keys.win_key_exclusions;
        if exclusions.is_empty() {
            "none".to_owned()
        } else {
            exclusions.join(", ")
        }
    }

    /// Apply the "leave the Windows key to" field: a comma-separated list of
    /// program names or `none`; anything else is refused under the row.
    fn apply_leave_win_key_to(&mut self, text: &str) -> Option<SettingsOutcome> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        if !text.eq_ignore_ascii_case("none")
            && crate::config::parse_leave_win_key_to(text).is_err()
        {
            self.note = Some((RowId::LeaveWinKeyTo, Phrase::new(copy::LEAVE_WIN_KEY_TO_NOT_A_LIST)));
            return Some(SettingsOutcome::redraw(true));
        }
        if text.eq_ignore_ascii_case(&self.leave_win_key_to_text()) {
            return None;
        }
        let label = super::values::choice_step(copy::LEAVE_WIN_KEY_TO_STEP).with("choice", text);
        Some(self.commit_edits((vec![Edit::LeaveWinKeyTo(text.to_owned())], label), Some(RowId::LeaveWinKeyTo)))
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
            super::shortcut_list::follow_typing(&mut self.model.shortcuts.view, row, field.edit.text());
        }
        if field.row.is_none() && changed {
            let typed = field.edit.clone();
            // The step under the results keeps where it was left.
            self.keep_step();
            self.search = typed;
            self.search_hits = self.find(self.search.text());
            self.scroll = match self.search.text().trim().is_empty() {
                true => self.history.current().scroll,
                false => 0.0,
            };
            self.confirm = None;
        }
        SettingsOutcome::redraw(true)
    }
}

/// Whether `row` is a `#RRGGBB` field, whose refused text stays in it.
fn is_colour_field(row: RowId) -> bool {
    matches!(row, RowId::Seed(_) | RowId::CustomAccent | RowId::AddObjectColour)
}
