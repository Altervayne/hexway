//! A text field's model: the text, a caret between characters, and
//! whether everything is selected (Ctrl+A). Typing replaces a selection,
//! Backspace and Delete remove around the caret, and the arrows, Home and End
//! move it. Every edit reports whether anything changed, so a key that does
//! nothing repaints nothing. Ctrl+Z takes the last change to the text back,
//! and a second one puts it again, as a plain text box does.

/// The longest text a field holds, in characters.
const MAXIMUM_CHARACTERS: usize = 256;

/// The text being edited.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) struct TextEdit {
    text: String,
    /// The caret, as a count of characters before it.
    caret: usize,
    all_selected: bool,
    /// The text and caret before the last change to the text.
    previous: Option<(String, usize)>,
}

impl TextEdit {
    /// A field holding `text`, all of it selected, so typing replaces it.
    pub(in crate::ui) fn with_text(text: &str) -> TextEdit {
        let mut query = TextEdit::default();
        query.insert(text);
        query.select_all();
        query.previous = None;
        query
    }

    pub(in crate::ui) fn text(&self) -> &str {
        &self.text
    }

    pub(in crate::ui) fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub(in crate::ui) fn all_selected(&self) -> bool {
        self.all_selected && !self.text.is_empty()
    }

    /// The text before the caret, for placing it.
    pub(in crate::ui) fn before_caret(&self) -> &str {
        &self.text[..self.byte_index(self.caret)]
    }

    fn byte_index(&self, characters: usize) -> usize {
        self.text
            .char_indices()
            .nth(characters)
            .map_or(self.text.len(), |(index, _)| index)
    }

    fn length(&self) -> usize {
        self.text.chars().count()
    }

    /// Replace a selection, then insert `text` at the caret.
    pub(in crate::ui) fn insert(&mut self, text: &str) -> bool {
        self.changing(|edit| edit.insert_text(text, MAXIMUM_CHARACTERS))
    }

    /// Insert as `insert` does, keeping the text to `cap` characters: what
    /// would pass it is left out.
    pub(in crate::ui) fn insert_within(&mut self, text: &str, cap: usize) -> bool {
        self.changing(|edit| edit.insert_text(text, cap.min(MAXIMUM_CHARACTERS)))
    }

    /// Remove the selection, or the character before the caret.
    pub(in crate::ui) fn backspace(&mut self) -> bool {
        self.changing(Self::backspace_text)
    }

    /// Remove the selection, or the character after the caret.
    pub(in crate::ui) fn delete(&mut self) -> bool {
        self.changing(Self::delete_text)
    }

    /// Empty the field.
    pub(in crate::ui) fn clear(&mut self) -> bool {
        self.changing(Self::clear_text)
    }

    /// Take the last change to the text back, or put it again after an undo.
    pub(in crate::ui) fn undo(&mut self) -> bool {
        let Some((text, caret)) = self.previous.take() else {
            return false;
        };
        let now = (std::mem::replace(&mut self.text, text), self.caret);
        self.caret = caret;
        self.all_selected = false;
        self.previous = Some(now);
        true
    }

    /// Run `edit`, keeping what the text was when it changes it.
    fn changing(&mut self, edit: impl FnOnce(&mut Self) -> bool) -> bool {
        let before = (self.text.clone(), self.caret);
        let changed = edit(self);
        if changed && self.text != before.0 {
            self.previous = Some(before);
        }
        changed
    }

    fn insert_text(&mut self, text: &str, cap: usize) -> bool {
        let room = cap.saturating_sub(if self.all_selected() { 0 } else { self.length() });
        let inserted: String = text
            .chars()
            .filter(|character| !character.is_control())
            .take(room)
            .collect();
        if inserted.is_empty() {
            return false;
        }
        if self.all_selected() {
            self.text.clear();
            self.caret = 0;
        }
        self.all_selected = false;
        let at = self.byte_index(self.caret);
        self.text.insert_str(at, &inserted);
        self.caret += inserted.chars().count();
        true
    }

    fn backspace_text(&mut self) -> bool {
        if self.all_selected() {
            return self.clear_text();
        }
        if self.caret == 0 {
            return false;
        }
        let start = self.byte_index(self.caret - 1);
        let end = self.byte_index(self.caret);
        self.text.replace_range(start..end, "");
        self.caret -= 1;
        true
    }

    fn delete_text(&mut self) -> bool {
        if self.all_selected() {
            return self.clear_text();
        }
        if self.caret >= self.length() {
            return false;
        }
        let start = self.byte_index(self.caret);
        let end = self.byte_index(self.caret + 1);
        self.text.replace_range(start..end, "");
        true
    }

    /// Move the caret by `step` characters, or to an end; a move ends a
    /// selection at the side it moves toward.
    pub(in crate::ui) fn move_caret(&mut self, step: isize) -> bool {
        let length = self.length();
        let target = if self.all_selected() {
            if step < 0 { 0 } else { length }
        } else {
            (self.caret as isize + step).clamp(0, length as isize) as usize
        };
        let changed = target != self.caret || self.all_selected();
        self.caret = target;
        self.all_selected = false;
        changed
    }

    pub(in crate::ui) fn caret_to_start(&mut self) -> bool {
        self.move_caret(isize::MIN / 2)
    }

    pub(in crate::ui) fn caret_to_end(&mut self) -> bool {
        self.move_caret(isize::MAX / 2)
    }

    pub(in crate::ui) fn select_all(&mut self) -> bool {
        let changed = !self.all_selected() && !self.text.is_empty();
        self.all_selected = true;
        self.caret = self.length();
        changed
    }

    fn clear_text(&mut self) -> bool {
        let changed = !self.text.is_empty();
        self.text.clear();
        self.caret = 0;
        self.all_selected = false;
        changed
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::TextEdit;

    fn typed(text: &str) -> TextEdit {
        let mut query = TextEdit::default();
        query.insert(text);
        query
    }

    #[test]
    fn undo_takes_the_last_change_back_and_a_second_puts_it_again() {
        let mut query = typed("cat");
        assert!(query.backspace());
        assert_eq!(query.text(), "ca");
        assert!(query.undo());
        assert_eq!(query.text(), "cat");
        assert!(query.undo());
        assert_eq!(query.text(), "ca");
        assert!(
            !TextEdit::with_text("40").undo(),
            "a field opens with nothing to undo"
        );
    }

    #[test]
    fn select_all_then_backspace_clears_and_typing_replaces() {
        let mut query = typed("brow");
        assert!(query.select_all());
        assert!(query.backspace());
        assert!(query.is_empty());
        let mut query = typed("brow");
        query.select_all();
        query.insert("x");
        assert_eq!(query.text(), "x");
        assert!(!query.backspace() || query.is_empty());
    }

    #[test]
    fn the_caret_moves_and_edits_around_it_by_character() {
        let mut query = typed("caf\u{E9}s");
        assert!(query.move_caret(-1));
        assert_eq!(query.before_caret(), "caf\u{E9}");
        assert!(query.backspace());
        assert_eq!(query.text(), "cafs");
        assert!(query.caret_to_start());
        assert!(!query.backspace());
        assert!(query.delete());
        assert_eq!(query.text(), "afs");
        assert!(!query.move_caret(-1));
        query.insert("b");
        assert_eq!(query.text(), "bafs");
    }

    #[test]
    fn a_backspace_on_an_empty_query_changes_nothing() {
        let mut query = TextEdit::default();
        assert!(!query.backspace());
        assert!(!query.delete());
        assert!(!query.select_all());
        assert!(!query.insert("\u{7}"));
    }
}
