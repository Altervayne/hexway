//! The keys every text field answers the same way: the arrows, Home and End
//! (Shift stretches the selection, Ctrl goes by word), Backspace and Delete
//! (Ctrl takes a word), Ctrl+A, Ctrl+Z and Ctrl+Y, and Ctrl+C, Ctrl+X and
//! Ctrl+V, whose clipboard work is asked of the application rather than done
//! here, since only it can reach the clipboard. What a paste brings is made
//! one line here too.

// -- Crate Imports --
use super::text_edit::TextEdit;
use crate::ui::start::{StartKey, StartModifiers};

/// One thing a field can be asked to do, by a key or its menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum TextCommand {
    /// Left or Right; by word with Ctrl, stretching the selection with Shift.
    Step { forward: bool, word: bool, extend: bool },
    /// Home or End, stretching the selection with Shift.
    Edge { end: bool, extend: bool },
    /// Backspace, or Ctrl+Backspace for the word before the caret.
    EraseBefore { word: bool },
    /// Delete, or Ctrl+Delete for the word after the caret.
    EraseAfter { word: bool },
    SelectAll,
    Undo,
    Redo,
    Copy,
    Cut,
    Paste,
}

/// What a field asks of the clipboard after a command.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) enum ClipboardWish {
    #[default]
    None,
    /// Put this text on the clipboard.
    Put(String),
    /// Read the clipboard and paste what it holds.
    Fetch,
}

/// What a command did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) struct TextApplied {
    /// Anything a field draws changed: the text, the caret or the selection.
    pub(in crate::ui) changed: bool,
    /// The text itself changed.
    pub(in crate::ui) text_changed: bool,
    pub(in crate::ui) clipboard: ClipboardWish,
}

/// The line breaks a pasted text may hold.
const LINE_BREAKS: [char; 5] = ['\r', '\n', '\u{85}', '\u{2028}', '\u{2029}'];

/// Text pasted into a one-line field: each run of line breaks one space, the
/// ends trimmed.
pub(in crate::ui) fn pasted_line(text: &str) -> String {
    text.split(LINE_BREAKS)
        .filter(|line| !line.trim().is_empty())
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The first line of a pasted text, for a field that keeps only one.
pub(in crate::ui) fn first_line(text: &str) -> &str {
    text.split(LINE_BREAKS).next().unwrap_or_default().trim()
}

/// The command a key asks of a field, or `None` for a key a field leaves to
/// the surface it sits on.
pub(in crate::ui) fn text_command(key: StartKey, modifiers: StartModifiers) -> Option<TextCommand> {
    let (word, extend) = (modifiers.control, modifiers.shift);
    Some(match key {
        StartKey::Left | StartKey::Right => TextCommand::Step {
            forward: key == StartKey::Right,
            word,
            extend,
        },
        StartKey::Home | StartKey::End => TextCommand::Edge {
            end: key == StartKey::End,
            extend,
        },
        StartKey::Backspace => TextCommand::EraseBefore { word },
        StartKey::Delete => TextCommand::EraseAfter { word },
        StartKey::SelectAll => TextCommand::SelectAll,
        StartKey::Undo => TextCommand::Undo,
        StartKey::Redo => TextCommand::Redo,
        StartKey::Copy => TextCommand::Copy,
        StartKey::Cut => TextCommand::Cut,
        StartKey::Paste => TextCommand::Paste,
        _ => return None,
    })
}

impl TextEdit {
    /// Do `command`, reporting what changed and what the clipboard is asked.
    pub(in crate::ui) fn apply(&mut self, command: TextCommand) -> TextApplied {
        let before = self.text().to_owned();
        let mut clipboard = ClipboardWish::None;
        let changed = match command {
            TextCommand::Step { forward, word: true, extend } => self.move_by_word(forward, extend),
            TextCommand::Step { forward, word: false, extend } => {
                let step = if forward { 1 } else { -1 };
                match extend {
                    true => self.extend_caret(step),
                    false => self.move_caret(step),
                }
            }
            TextCommand::Edge { end, extend } => {
                let index = if end { self.length() } else { 0 };
                self.place_caret(index, extend)
            }
            TextCommand::EraseBefore { word: true } => self.delete_word_before(),
            TextCommand::EraseBefore { word: false } => self.backspace(),
            TextCommand::EraseAfter { word: true } => self.delete_word_after(),
            TextCommand::EraseAfter { word: false } => self.delete(),
            TextCommand::SelectAll => self.select_all(),
            TextCommand::Undo => self.undo(),
            TextCommand::Redo => self.redo(),
            TextCommand::Copy => {
                let selected = self.selected_text();
                if !selected.is_empty() {
                    clipboard = ClipboardWish::Put(selected.to_owned());
                }
                false
            }
            TextCommand::Cut => match self.cut() {
                Some(taken) => {
                    clipboard = ClipboardWish::Put(taken);
                    true
                }
                None => false,
            },
            TextCommand::Paste => {
                clipboard = ClipboardWish::Fetch;
                false
            }
        };
        TextApplied {
            changed,
            text_changed: self.text() != before,
            clipboard,
        }
    }
}
