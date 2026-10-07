//! The search field's text model: the query, a caret between characters, and
//! whether everything is selected (Ctrl+A). Typing replaces a selection,
//! Backspace and Delete remove around the caret, and the arrows, Home and End
//! move it. Every edit reports whether anything changed, so a key that does
//! nothing repaints nothing.

/// The longest query the field holds, in characters.
const MAXIMUM_CHARACTERS: usize = 256;

/// The search query being edited.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Query {
    text: String,
    /// The caret, as a count of characters before it.
    caret: usize,
    all_selected: bool,
}

impl Query {
    /// A field holding `text`, all of it selected, so typing replaces it.
    pub(super) fn with_text(text: &str) -> Query {
        let mut query = Query::default();
        query.insert(text);
        query.select_all();
        query
    }

    pub(super) fn text(&self) -> &str {
        &self.text
    }

    pub(super) fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub(super) fn all_selected(&self) -> bool {
        self.all_selected && !self.text.is_empty()
    }

    /// The text before the caret, for placing it.
    pub(super) fn before_caret(&self) -> &str {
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
    pub(super) fn insert(&mut self, text: &str) -> bool {
        let room =
            MAXIMUM_CHARACTERS.saturating_sub(if self.all_selected { 0 } else { self.length() });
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

    /// Remove the selection, or the character before the caret.
    pub(super) fn backspace(&mut self) -> bool {
        if self.all_selected() {
            return self.clear();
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

    /// Remove the selection, or the character after the caret.
    pub(super) fn delete(&mut self) -> bool {
        if self.all_selected() {
            return self.clear();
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
    pub(super) fn move_caret(&mut self, step: isize) -> bool {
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

    pub(super) fn caret_to_start(&mut self) -> bool {
        self.move_caret(isize::MIN / 2)
    }

    pub(super) fn caret_to_end(&mut self) -> bool {
        self.move_caret(isize::MAX / 2)
    }

    pub(super) fn select_all(&mut self) -> bool {
        let changed = !self.all_selected() && !self.text.is_empty();
        self.all_selected = true;
        self.caret = self.length();
        changed
    }

    /// Empty the field.
    pub(super) fn clear(&mut self) -> bool {
        let changed = !self.text.is_empty();
        *self = Query::default();
        changed
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Query;

    fn typed(text: &str) -> Query {
        let mut query = Query::default();
        query.insert(text);
        query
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
        let mut query = Query::default();
        assert!(!query.backspace());
        assert!(!query.delete());
        assert!(!query.select_all());
        assert!(!query.insert("\u{7}"));
    }
}
