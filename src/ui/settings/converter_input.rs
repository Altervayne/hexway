//! The keyboard and the pointer in the converter window. Its key table
//! decides Enter, Esc, Ctrl+Shift+S, Ctrl+F and Ctrl+Up and Down; Tab and
//! Shift+Tab walk the search box, the rail, From's field and unit, Swap, To's
//! field and unit, then Copy while it has a result, each text field taken
//! with its text selected. A field with the focus takes the typing and the
//! keys every field shares, Copy and Cut handing their text to the
//! application and Paste asking it for the clipboard's. Up and Down step a
//! unit button's unit; Space presses a button. A press on a field puts the
//! caret where it lands, a drag selects, a second press takes a word. The
//! rail's keys are in `converter_rail_input`, the unit picker's in
//! `converter_picker_input`.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::capture::{ChordKey, ChordKeyEvent};
use super::converter_tool_input::edit_in;
use super::outcome::{CaptionCommand, SettingsAction, SettingsOutcome};
use super::target::Target;
use crate::render::LogicalPoint;
use crate::ui::controls::{ClipboardWish, TextEdit, pasted_line, text_command};
use crate::ui::converter::{
    ConverterTarget, DPI_LAYOUT, KeyCommand, ROW_LAYOUT, SEARCH_LAYOUT, Side, chord_command, key_command,
};
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

/// A text field that can have the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Typed {
    Number(Side),
    Search,
    /// A row of a Tools page's card.
    Row(usize),
    /// The pixel density.
    Dpi,
}

impl SettingsView {
    /// Fold one key in.
    pub(super) fn converter_key(&mut self, event: StartKeyEvent, now: Instant) -> SettingsOutcome {
        if let StartKeyEvent::Character(character) = event
            && let Some(outcome) = self.converter_picker_character(character, now)
        {
            return outcome;
        }
        match event {
            StartKeyEvent::Character(character) => match (self.focus, self.converter_typed()) {
                (_, Some(typed)) => self.converter_edit_typed(typed, |edit| edit.insert(&character.to_string())),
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
        if let Some(outcome) = self.converter_picker_key(key, modifiers, repeat, now) {
            return outcome;
        }
        let typed = self.converter_typed();
        let step = if key == StartKey::Down { 1 } else { -1 };
        match (key_command(key, modifiers), key) {
            (Some(KeyCommand::Copy), _) if repeat => SettingsOutcome::unchanged(),
            // Enter presses the button with the focus, takes the search's
            // hit, and copies from a field: the result on the unit page, the
            // row's code on a Tools page.
            (Some(KeyCommand::Copy), _) => match self.focus {
                Some(
                    target @ Target::Converter(
                        ConverterTarget::Swap | ConverterTarget::Unit(_) | ConverterTarget::ModeChoice | ConverterTarget::WidthChoice,
                    ),
                ) => self.activate(target, now),
                Some(Target::Converter(ConverterTarget::Search)) => self.converter_commit_search(),
                Some(Target::Converter(ConverterTarget::Row(at))) => self.converter_copy_row(at, now),
                _ if self.converter_on_tool() => SettingsOutcome::unchanged(),
                _ => self.activate(Target::Converter(ConverterTarget::Copy), now),
            },
            // Esc empties the search before it closes the window.
            (Some(KeyCommand::Close), _) => match self.converter_clear_search() {
                Some(outcome) => outcome,
                None => SettingsOutcome::action(SettingsAction::Caption(CaptionCommand::Close)),
            },
            (Some(KeyCommand::Swap), _) if self.converter_on_tool() => SettingsOutcome::unchanged(),
            (Some(KeyCommand::Swap), _) => self.activate(Target::Converter(ConverterTarget::Swap), now),
            (Some(KeyCommand::Category), _) => self.converter_step_category(step),
            (Some(KeyCommand::Search), _) => self.converter_take_focus(ConverterTarget::Search),
            (None, StartKey::Tab) => self.move_converter_focus(!modifiers.shift),
            (None, StartKey::Up | StartKey::Down) => match self.focus {
                Some(Target::Converter(ConverterTarget::Unit(side))) => {
                    let catalog = self.catalog;
                    let stepped = self.converter.as_mut().is_some_and(|state| state.model.step_unit(side, step, catalog));
                    SettingsOutcome::redraw(stepped)
                }
                Some(Target::Converter(ConverterTarget::Rail)) => self.converter_step_category(step),
                Some(Target::Converter(ConverterTarget::Search)) => self.converter_search_arrow(step),
                _ => SettingsOutcome::unchanged(),
            },
            (None, StartKey::Left | StartKey::Right)
                if matches!(self.focus, Some(Target::Converter(ConverterTarget::ModeChoice | ConverterTarget::WidthChoice))) =>
            {
                match self.focus {
                    Some(Target::Converter(choice)) => self.converter_choose(choice, key == StartKey::Right),
                    _ => SettingsOutcome::unchanged(),
                }
            }
            (None, StartKey::Home | StartKey::End) if self.focus == Some(Target::Converter(ConverterTarget::Rail)) => {
                self.converter_end_category(key == StartKey::End)
            }
            (None, _) => match (typed, text_command(key, modifiers)) {
                (Some(typed), Some(command)) => {
                    let mut wish = ClipboardWish::None;
                    let mut outcome = self.converter_edit_typed(typed, |edit| {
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
            Some(KeyCommand::Swap) if !event.released && !self.converter_on_tool() => {
                self.activate(Target::Converter(ConverterTarget::Swap), Instant::now())
            }
            _ => SettingsOutcome::unchanged(),
        }
    }

    /// The clipboard's text, its lines joined by spaces, typed into the field
    /// with the focus.
    pub(super) fn converter_paste(&mut self, text: &str) -> SettingsOutcome {
        match self.converter_typed() {
            Some(typed) => self.converter_edit_typed(typed, |edit| edit.insert(&pasted_line(text))),
            None => SettingsOutcome::unchanged(),
        }
    }

    /// A press at `position`: on a field or the search box, it takes the
    /// focus and the caret lands where the press did. `None` off them.
    pub(super) fn converter_field_press(&mut self, position: LogicalPoint, shift: bool, now: Instant) -> Option<SettingsOutcome> {
        if let Some(outcome) = self.converter_thumb_press(position) {
            return Some(outcome);
        }
        let typed = match self.hit_at(position) {
            Some(Target::Converter(ConverterTarget::Field(side))) => Typed::Number(side),
            Some(Target::Converter(ConverterTarget::Search)) => Typed::Search,
            Some(Target::Converter(ConverterTarget::Row(at))) => Typed::Row(at),
            Some(Target::Converter(ConverterTarget::Dpi)) => Typed::Dpi,
            _ => return None,
        };
        let target = Some(Target::Converter(typed.target()));
        if self.focus != target {
            self.focus = target;
            self.caret = None;
        }
        self.focus_visible = false;
        let catalog = self.catalog;
        let state = self.converter.as_mut()?;
        state.close_picker();
        let layout = state.layout_at(typed.layout_place()).cloned();
        let pointer = &mut self.text_pointer;
        let press = |edit: &mut TextEdit| pointer.press(edit, layout.as_ref(), position, shift, now);
        edit_in(state, typed, catalog, press);
        self.caret_generation += 1;
        Some(SettingsOutcome::redraw(true))
    }

    /// The pointer moved while a press selects in the field with the focus.
    pub(super) fn converter_field_drag(&mut self, position: LogicalPoint) -> Option<SettingsOutcome> {
        let typed = self.converter_typed()?;
        let catalog = self.catalog;
        let state = self.converter.as_mut()?;
        let layout = state.layout_at(typed.layout_place()).cloned();
        let pointer = &mut self.text_pointer;
        let drag = |edit: &mut TextEdit| pointer.drag(edit, layout.as_ref(), position);
        let changed = edit_in(state, typed, catalog, drag);
        if changed {
            self.caret_generation += 1;
        }
        Some(SettingsOutcome::redraw(changed))
    }

    /// The text field with the focus, if one has it.
    pub(super) fn converter_typed(&self) -> Option<Typed> {
        match self.focus {
            Some(Target::Converter(ConverterTarget::Field(side))) => Some(Typed::Number(side)),
            Some(Target::Converter(ConverterTarget::Search)) => Some(Typed::Search),
            Some(Target::Converter(ConverterTarget::Row(at))) => Some(Typed::Row(at)),
            Some(Target::Converter(ConverterTarget::Dpi)) => Some(Typed::Dpi),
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

    /// Edit the text field `typed` with `apply`.
    fn converter_edit_typed(&mut self, typed: Typed, apply: impl FnOnce(&mut TextEdit) -> bool) -> SettingsOutcome {
        match typed {
            Typed::Number(side) => self.converter_edit(side, apply),
            Typed::Search => self.converter_search_edit(apply),
            Typed::Row(at) => self.converter_row_edit(at, apply),
            Typed::Dpi => self.converter_dpi_edit(apply),
        }
    }

    /// Tab or Shift+Tab: the next stop round the window, Copy only while it
    /// has a result.
    fn move_converter_focus(&mut self, forward: bool) -> SettingsOutcome {
        let stops = self.converter_stops();
        if stops.is_empty() {
            return SettingsOutcome::unchanged();
        }
        let at = stops.iter().position(|stop| self.focus == Some(Target::Converter(*stop)));
        let next = match (at, forward) {
            (Some(at), true) => (at + 1) % stops.len(),
            (Some(at), false) => (at + stops.len() - 1) % stops.len(),
            (None, true) => 0,
            (None, false) => stops.len() - 1,
        };
        self.converter_take_focus(stops[next])
    }

    /// Give `stop` the focus; a text field is taken with its text selected.
    pub(super) fn converter_take_focus(&mut self, stop: ConverterTarget) -> SettingsOutcome {
        self.focus = Some(Target::Converter(stop));
        self.caret = None;
        if !matches!(stop, ConverterTarget::Unit(_))
            && let Some(state) = self.converter.as_mut()
        {
            state.close_picker();
        }
        match stop {
            ConverterTarget::Field(side) => {
                self.converter_edit(side, TextEdit::select_all);
            }
            ConverterTarget::Search => {
                self.converter_search_edit(TextEdit::select_all);
            }
            ConverterTarget::Row(at) => {
                self.converter_row_edit(at, TextEdit::select_all);
            }
            ConverterTarget::Dpi => {
                self.converter_dpi_edit(TextEdit::select_all);
            }
            // The rail's focus ring is on the kind shown, which may be scrolled away.
            ConverterTarget::Rail => {
                if let Some(state) = self.converter.as_mut() {
                    state.rail.reveal();
                }
            }
            _ => {}
        }
        SettingsOutcome::redraw(true)
    }
}

impl Typed {
    /// The control the field is.
    fn target(self) -> ConverterTarget {
        match self {
            Typed::Number(side) => ConverterTarget::Field(side),
            Typed::Search => ConverterTarget::Search,
            Typed::Row(at) => ConverterTarget::Row(at),
            Typed::Dpi => ConverterTarget::Dpi,
        }
    }

    /// Where the field's text is kept among the layouts of the last frame.
    fn layout_place(self) -> usize {
        match self {
            Typed::Number(side) => side.index(),
            Typed::Search => SEARCH_LAYOUT,
            Typed::Row(at) => ROW_LAYOUT + at,
            Typed::Dpi => DPI_LAYOUT,
        }
    }
}
