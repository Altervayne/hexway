//! A text field's model: the text, a caret between characters, and a
//! selection from an anchor to the caret. Typing replaces a selection,
//! Backspace and Delete remove it or the cluster beside the caret, the
//! arrows, Home and End move the caret (with Shift, they stretch the
//! selection), and Ctrl moves and deletes by word. Every edit reports whether
//! anything changed, so a key that does nothing repaints nothing. Ctrl+Z takes
//! the last change to the text back, and a second one, or Ctrl+Y, puts it
//! again, as a plain text box does.

// -- Crate Imports --
use super::text_words::{cluster_end, cluster_start, run_around, word_start_after, word_start_before};

/// The longest text a field holds, in characters.
const MAXIMUM_CHARACTERS: usize = 256;

/// The text being edited.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) struct TextEdit {
    text: String,
    /// The caret, as a count of characters before it.
    caret: usize,
    /// Where the selection began; the caret itself when nothing is selected.
    anchor: usize,
    /// The text and caret before the last change to the text.
    previous: Option<(String, usize)>,
    /// The last change was taken back: Ctrl+Y puts it again.
    undone: bool,
}

impl TextEdit {
    /// A field holding `text`, all of it selected, so typing replaces it.
    pub(in crate::ui) fn with_text(text: &str) -> TextEdit {
        let mut query = TextEdit::default();
        query.insert(text);
        query.select_all();
        query.previous = None;
        query.undone = false;
        query
    }

    pub(in crate::ui) fn text(&self) -> &str {
        &self.text
    }

    pub(in crate::ui) fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// The caret, in characters from the start.
    pub(in crate::ui) fn caret(&self) -> usize {
        self.caret
    }

    /// The selected characters, start before end; `None` when nothing is.
    pub(in crate::ui) fn selection(&self) -> Option<(usize, usize)> {
        (self.anchor != self.caret).then(|| (self.anchor.min(self.caret), self.anchor.max(self.caret)))
    }

    /// Whether the whole text is selected.
    pub(in crate::ui) fn selects_all(&self) -> bool {
        self.selection() == Some((0, self.length()))
    }

    /// The selected text, empty when nothing is selected.
    pub(in crate::ui) fn selected_text(&self) -> &str {
        match self.selection() {
            Some((start, end)) => &self.text[self.byte_index(start)..self.byte_index(end)],
            None => "",
        }
    }

    fn byte_index(&self, characters: usize) -> usize {
        self.text
            .char_indices()
            .nth(characters)
            .map_or(self.text.len(), |(index, _)| index)
    }

    pub(in crate::ui) fn length(&self) -> usize {
        self.text.chars().count()
    }

    fn characters(&self) -> Vec<char> {
        self.text.chars().collect()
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

    /// Remove the selection, or the cluster before the caret.
    pub(in crate::ui) fn backspace(&mut self) -> bool {
        self.changing(|edit| {
            let from = cluster_start(&edit.characters(), edit.caret);
            edit.remove_selection_or(from, edit.caret)
        })
    }

    /// Remove the selection, or the cluster after the caret.
    pub(in crate::ui) fn delete(&mut self) -> bool {
        self.changing(|edit| {
            let to = cluster_end(&edit.characters(), edit.caret);
            edit.remove_selection_or(edit.caret, to)
        })
    }

    /// Remove the selection, or back to the start of the word before the
    /// caret.
    pub(in crate::ui) fn delete_word_before(&mut self) -> bool {
        self.changing(|edit| {
            let from = word_start_before(&edit.characters(), edit.caret);
            edit.remove_selection_or(from, edit.caret)
        })
    }

    /// Remove the selection, or on to the start of the next word.
    pub(in crate::ui) fn delete_word_after(&mut self) -> bool {
        self.changing(|edit| {
            let to = word_start_after(&edit.characters(), edit.caret);
            edit.remove_selection_or(edit.caret, to)
        })
    }

    /// Remove the selection, handing back what it held.
    pub(in crate::ui) fn cut(&mut self) -> Option<String> {
        let taken = self.selected_text().to_owned();
        if taken.is_empty() {
            return None;
        }
        self.changing(|edit| edit.remove_selection_or(edit.caret, edit.caret));
        Some(taken)
    }

    /// Empty the field.
    pub(in crate::ui) fn clear(&mut self) -> bool {
        self.changing(Self::clear_text)
    }

    /// Whether there is a change to take back.
    #[cfg(test)]
    pub(in crate::ui) fn can_undo(&self) -> bool {
        self.previous.is_some()
    }

    /// Take the last change to the text back, or put it again after an undo.
    pub(in crate::ui) fn undo(&mut self) -> bool {
        let Some((text, caret)) = self.previous.take() else {
            return false;
        };
        let now = (std::mem::replace(&mut self.text, text), self.caret);
        self.caret = caret;
        self.anchor = caret;
        self.previous = Some(now);
        self.undone = !self.undone;
        true
    }

    /// Put back the change the last undo took, if it was one.
    pub(in crate::ui) fn redo(&mut self) -> bool {
        self.undone && self.undo()
    }

    /// Run `edit`, keeping what the text was when it changes it.
    fn changing(&mut self, edit: impl FnOnce(&mut Self) -> bool) -> bool {
        let before = (self.text.clone(), self.caret);
        let changed = edit(self);
        if changed && self.text != before.0 {
            self.previous = Some(before);
            self.undone = false;
        }
        changed
    }

    fn insert_text(&mut self, text: &str, cap: usize) -> bool {
        let selected = self.selection().map_or(0, |(start, end)| end - start);
        let room = cap.saturating_sub(self.length() - selected);
        let inserted: String = text
            .chars()
            .filter(|character| !character.is_control())
            .take(room)
            .collect();
        if inserted.is_empty() {
            return false;
        }
        self.remove_selection_or(self.caret, self.caret);
        let at = self.byte_index(self.caret);
        self.text.insert_str(at, &inserted);
        self.caret += inserted.chars().count();
        self.anchor = self.caret;
        true
    }

    /// Remove the selection, or the characters from `from` to `to` when
    /// nothing is selected. Reports whether anything went.
    fn remove_selection_or(&mut self, from: usize, to: usize) -> bool {
        let (start, end) = self.selection().unwrap_or((from, to));
        self.caret = start;
        self.anchor = start;
        if start == end {
            return false;
        }
        let range = self.byte_index(start)..self.byte_index(end);
        self.text.replace_range(range, "");
        true
    }

    /// Move the caret by `step` characters, or to an end; a move ends a
    /// selection at the side it moves toward.
    pub(in crate::ui) fn move_caret(&mut self, step: isize) -> bool {
        let target = match self.selection() {
            Some((start, end)) => {
                if step < 0 {
                    start
                } else {
                    end
                }
            }
            None => self.stepped(step),
        };
        self.place_caret(target, false)
    }

    /// Move the caret by `step` characters keeping the anchor, so the
    /// selection stretches or shrinks.
    pub(in crate::ui) fn extend_caret(&mut self, step: isize) -> bool {
        self.place_caret(self.stepped(step), true)
    }

    /// The caret stop one cluster on, forward for a positive `step`.
    fn stepped(&self, step: isize) -> usize {
        let characters = self.characters();
        match step {
            0 => self.caret,
            _ if step > 0 => cluster_end(&characters, self.caret),
            _ => cluster_start(&characters, self.caret),
        }
    }

    /// Move the caret to the start of the word before it, or past the next
    /// word, stretching the selection when `extend`.
    pub(in crate::ui) fn move_by_word(&mut self, forward: bool, extend: bool) -> bool {
        let characters = self.characters();
        let target = match (forward, self.selection().filter(|_| !extend)) {
            (false, Some((start, _))) => word_start_before(&characters, start),
            (true, Some((_, end))) => word_start_after(&characters, end),
            (false, None) => word_start_before(&characters, self.caret),
            (true, None) => word_start_after(&characters, self.caret),
        };
        self.place_caret(target, extend)
    }

    /// Put the caret at `index`; with `extend` the anchor stays, so the
    /// selection runs from it to the caret.
    pub(in crate::ui) fn place_caret(&mut self, index: usize, extend: bool) -> bool {
        let index = index.min(self.length());
        let anchor = if extend { self.anchor } else { index };
        let changed = (index, anchor) != (self.caret, self.anchor);
        self.caret = index;
        self.anchor = anchor;
        changed
    }

    /// Select the word, the spaces or the symbols the character at `index`
    /// belongs to.
    pub(in crate::ui) fn select_run_at(&mut self, index: usize) -> bool {
        let (start, end) = run_around(&self.characters(), index);
        let changed = (start, end) != (self.anchor, self.caret);
        self.anchor = start;
        self.caret = end;
        changed
    }

    pub(in crate::ui) fn select_all(&mut self) -> bool {
        let changed = !self.selects_all() && !self.text.is_empty();
        self.anchor = 0;
        self.caret = self.length();
        changed
    }

    fn clear_text(&mut self) -> bool {
        let changed = !self.text.is_empty();
        self.text.clear();
        self.caret = 0;
        self.anchor = 0;
        changed
    }
}
