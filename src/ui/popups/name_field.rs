//! A hive form's name field, on the text model every field edits through:
//! typing, the arrows, Home and End, Backspace and Delete, Ctrl+A, Ctrl+Z and
//! Ctrl+Y, and the clipboard, up to 40 characters. Where its caret stops fall
//! and how far its text slides are measured before each frame, so the
//! drawing and the pointer agree; a press puts the caret where it lands, a
//! drag selects, a double click takes a word.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::controls::{FieldLayout, TextApplied, TextCommand, TextEdit, TextPointer, slid};

/// The longest name the field takes, in characters.
pub(super) const LONGEST_NAME: usize = 40;
/// The field's inset in its row, its half height, and its text's inset in it.
const FIELD_INSET: f32 = 4.0;
const HALF_HEIGHT: f32 = 16.0;
const TEXT_INSET: f32 = 10.0;
/// The room the caret takes past the last character.
const CARET_ROOM: f32 = 3.0;

/// The field's box in its row's box.
pub(super) fn field_box(row: LogicalRect) -> LogicalRect {
    let middle = (row.top + row.bottom) / 2.0;
    LogicalRect {
        left: row.left + FIELD_INSET,
        top: middle - HALF_HEIGHT,
        right: row.right - FIELD_INSET,
        bottom: middle + HALF_HEIGHT,
    }
}

/// Where the field's text shows in its row's box.
pub(super) fn text_box(row: LogicalRect) -> LogicalRect {
    let field = field_box(row);
    LogicalRect {
        left: field.left + TEXT_INSET,
        right: field.right - TEXT_INSET,
        ..field
    }
}

/// The name being typed: shown all selected at first, so the first key
/// replaces it.
#[derive(Clone, Debug)]
pub struct NameField {
    edit: TextEdit,
    /// Each caret stop's x from the text's start, as last measured.
    stops: Vec<f32>,
    /// How far the text slides left to keep the caret in view.
    shift: f32,
    pointer: TextPointer,
}

/// Two fields are the same while they hold the same text, caret and
/// selection; where they were last measured is not part of that.
impl PartialEq for NameField {
    fn eq(&self, other: &NameField) -> bool {
        self.edit == other.edit
    }
}

impl Eq for NameField {}

impl NameField {
    pub(super) fn new(text: &str) -> NameField {
        NameField {
            edit: TextEdit::with_text(text),
            stops: Vec::new(),
            shift: 0.0,
            pointer: TextPointer::default(),
        }
    }

    pub(super) fn edit(&self) -> &TextEdit {
        &self.edit
    }

    pub(super) fn text(&self) -> &str {
        self.edit.text()
    }

    /// Type or paste `text` over the selection, as much as fits.
    pub(super) fn type_text(&mut self, text: &str) -> bool {
        self.edit.insert_within(text, LONGEST_NAME)
    }

    pub(super) fn apply(&mut self, command: TextCommand) -> TextApplied {
        self.edit.apply(command)
    }

    /// Keep the caret stops measured for the text as it reads, and slide the
    /// text only as far as keeps the caret inside `room`; a whole selection
    /// shows its start.
    pub(super) fn measure(&mut self, stops: Vec<f32>, room: f32) {
        let width = stops.last().copied().unwrap_or_default();
        let caret = stops.get(self.edit.caret()).copied().unwrap_or(width);
        self.shift = match self.edit.selects_all() {
            true => 0.0,
            false => slid(self.shift, caret, width, room - CARET_ROOM),
        };
        self.stops = stops;
    }

    /// Where the text is drawn in `text_box`.
    pub(super) fn layout(&self, text_box: LogicalRect) -> FieldLayout {
        FieldLayout::new(text_box, text_box.left - self.shift, &self.stops)
    }

    /// The text's width, as last measured.
    pub(super) fn text_width(&self) -> f32 {
        self.stops.last().copied().unwrap_or_default()
    }

    /// A press at `point` on the field shown in `text_box`.
    pub(super) fn press(&mut self, point: LogicalPoint, text_box: LogicalRect, now: Instant) -> bool {
        let layout = self.layout(text_box);
        self.pointer.press(&mut self.edit, Some(&layout), point, false, now)
    }

    /// The pointer moved to `point` with the press held.
    pub(super) fn drag(&mut self, point: LogicalPoint, text_box: LogicalRect) -> bool {
        let layout = self.layout(text_box);
        self.pointer.drag(&mut self.edit, Some(&layout), point)
    }

    pub(super) fn is_dragging(&self) -> bool {
        self.pointer.is_dragging()
    }

    /// The press ended.
    pub(super) fn release(&mut self) {
        self.pointer.release();
    }
}
