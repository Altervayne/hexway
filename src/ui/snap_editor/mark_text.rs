//! The text of a text mark as it is typed in its box: lines broken only where
//! a break was typed, at most `MAX_TEXT_CHARS` characters, a caret and a
//! selection that move by cluster and by word as a field's do, through the
//! same word breaker. The keys the box takes are `BoxKey`; the two that need
//! the text's layout, Up and Down, are the box's own.

// -- Crate Imports --
use crate::screen_tools::MAX_TEXT_CHARS;
use crate::ui::controls::{cluster_end, cluster_start, word_start_after, word_start_before};

/// A key an open text box takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxKey {
    /// A character typed, an input method's included.
    Type(char),
    /// Shift+Enter.
    NewLine,
    /// Enter or Esc: the box closes and keeps what it holds.
    Commit,
    /// Ctrl+Z: the box's text goes back to what it held as it opened.
    Revert,
    /// Backspace and Delete, by word with Ctrl.
    Back { word: bool },
    Forward { word: bool },
    /// The arrows, Home and End; Left and Right go by word with Ctrl, and
    /// each carries the selection with Shift.
    Left { word: bool, extend: bool },
    Right { word: bool, extend: bool },
    Up { extend: bool },
    Down { extend: bool },
    Home { extend: bool },
    End { extend: bool },
    SelectAll,
}

/// The text of a box, by character: the caret sits before the character of
/// its index, and the selection runs from `anchor` to it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkText {
    characters: Vec<char>,
    caret: usize,
    anchor: usize,
}

impl MarkText {
    /// `text`, cut at the cap, with the caret after it.
    pub fn new(text: &str) -> MarkText {
        let characters: Vec<char> = text.chars().take(MAX_TEXT_CHARS).collect();
        let end = characters.len();
        MarkText { characters, caret: end, anchor: end }
    }

    pub fn text(&self) -> String {
        self.characters.iter().collect()
    }

    pub fn len(&self) -> usize {
        self.characters.len()
    }

    pub fn is_empty(&self) -> bool {
        self.characters.is_empty()
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    /// The selection, from its first character to past its last.
    pub fn selected(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    /// Act on `key`. Whether the text, the caret or the selection changed;
    /// Commit, Up and Down change nothing here.
    pub fn apply(&mut self, key: BoxKey) -> bool {
        match key {
            BoxKey::Type(character) => self.type_character(character),
            BoxKey::NewLine => self.type_character('\n'),
            BoxKey::Back { word } => self.back(word),
            BoxKey::Forward { word } => self.forward(word),
            BoxKey::Left { word, extend } => self.place(self.stepped(false, word, extend), extend),
            BoxKey::Right { word, extend } => self.place(self.stepped(true, word, extend), extend),
            BoxKey::Home { extend } => self.place(self.line().0, extend),
            BoxKey::End { extend } => self.place(self.line().1, extend),
            BoxKey::SelectAll => {
                let before = (self.caret, self.anchor);
                (self.anchor, self.caret) = (0, self.len());
                before != (self.caret, self.anchor)
            }
            BoxKey::Commit | BoxKey::Revert | BoxKey::Up { .. } | BoxKey::Down { .. } => false,
        }
    }

    /// Whether the text holds nothing but white space, which a box keeps as
    /// no text at all.
    pub fn is_blank(&self) -> bool {
        self.characters.iter().all(|character| character.is_whitespace())
    }

    /// The selected text.
    pub fn selected_text(&self) -> String {
        let (from, to) = self.selected();
        self.characters[from..to].iter().collect()
    }

    /// Take the selection out. Whether there was one.
    pub fn remove_selected(&mut self) -> bool {
        self.remove_or(self.caret, self.caret)
    }

    /// Put `text` over the selection: its breaks kept, a Windows `\r\n` or a
    /// lone `\r` as one, every other control character left out, and as
    /// much of it as the cap leaves room for, never part of a cluster.
    /// Whether the text changed.
    pub fn paste(&mut self, text: &str) -> bool {
        let breaks = text.replace("\r\n", "\n").replace('\r', "\n");
        let plain: Vec<char> = breaks.chars().filter(|character| !character.is_control() || *character == '\n').collect();
        let (from, to) = self.selected();
        let room = MAX_TEXT_CHARS - (self.len() - (to - from));
        let end = if room >= plain.len() { plain.len() } else { cluster_start(&plain, room + 1) };
        if end == 0 && from == to {
            return false;
        }
        self.characters.splice(from..to, plain[..end].iter().copied());
        self.place(from + end, false);
        true
    }

    /// Type `character` over the selection: a break for `\n` or `\r`, and
    /// nothing for any other control character or past the cap. Whether the
    /// text changed.
    fn type_character(&mut self, character: char) -> bool {
        let character = if character == '\r' { '\n' } else { character };
        let (from, to) = self.selected();
        if (character.is_control() && character != '\n') || self.len() - (to - from) >= MAX_TEXT_CHARS {
            return false;
        }
        self.characters.splice(from..to, [character]);
        self.place(from + 1, false);
        true
    }

    /// Backspace: the selection when there is one, else the cluster or with
    /// Ctrl the word before the caret.
    fn back(&mut self, word: bool) -> bool {
        let from = if word { word_start_before(&self.characters, self.caret) } else { cluster_start(&self.characters, self.caret) };
        self.remove_or(from, self.caret)
    }

    /// Delete, as Backspace the other way.
    fn forward(&mut self, word: bool) -> bool {
        let to = if word { word_start_after(&self.characters, self.caret) } else { cluster_end(&self.characters, self.caret) };
        self.remove_or(self.caret, to)
    }

    /// Remove the selection, or with none the characters `from..to`.
    fn remove_or(&mut self, from: usize, to: usize) -> bool {
        let (start, end) = match self.selected() {
            (start, end) if start < end => (start, end),
            _ => (from, to),
        };
        if start >= end {
            return false;
        }
        self.characters.drain(start..end);
        self.place(start, false);
        true
    }

    /// The caret goes to `index`, carrying the selection's end with `extend`.
    /// Whether either end moved.
    pub fn place(&mut self, index: usize, extend: bool) -> bool {
        let before = (self.caret, self.anchor);
        self.caret = index.min(self.len());
        if !extend {
            self.anchor = self.caret;
        }
        before != (self.caret, self.anchor)
    }

    /// Where Left or Right take the caret: a cluster or a word along, or
    /// without Shift to the selection's own end.
    fn stepped(&self, forward: bool, word: bool, extend: bool) -> usize {
        let (from, to) = self.selected();
        if !extend && from < to {
            return if forward { to } else { from };
        }
        let characters = &self.characters;
        match (forward, word) {
            (false, false) => cluster_start(characters, self.caret),
            (false, true) => word_start_before(characters, self.caret),
            (true, false) => cluster_end(characters, self.caret),
            (true, true) => word_start_after(characters, self.caret),
        }
    }

    /// The start of the caret's line and its end, before its break.
    fn line(&self) -> (usize, usize) {
        let before = &self.characters[..self.caret];
        let start = before.iter().rposition(|character| *character == '\n').map_or(0, |at| at + 1);
        let after = &self.characters[self.caret..];
        let end = after.iter().position(|character| *character == '\n').map_or(self.len(), |at| self.caret + at);
        (start, end)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BoxKey, MarkText};
    use crate::screen_tools::MAX_TEXT_CHARS;

    fn typed(text: &str) -> MarkText {
        let mut typed = MarkText::default();
        for character in text.chars() {
            typed.apply(BoxKey::Type(character));
        }
        typed
    }

    #[test]
    fn typing_inserts_at_the_caret_and_enter_s_return_and_shift_enter_break_the_line_and_no_other_control_does() {
        let mut text = typed("Hllo");
        text.place(1, false);
        assert!(text.apply(BoxKey::Type('e')));
        assert_eq!((text.text().as_str(), text.caret()), ("Hello", 2));
        text.place(5, false);
        assert!(text.apply(BoxKey::NewLine) && text.apply(BoxKey::Type('\r')));
        assert_eq!(text.text(), "Hello\n\n");
        assert!(!text.apply(BoxKey::Type('\t')) && !text.apply(BoxKey::Type('\u{1B}')), "no tab, no escape");
        assert!(!text.apply(BoxKey::Commit), "Commit is the box's");
        assert_eq!(text.len(), 7);
    }

    #[test]
    fn the_text_holds_a_thousand_characters_and_typing_over_a_selection_at_the_cap_still_replaces_it() {
        let mut text = MarkText::new(&"e".repeat(MAX_TEXT_CHARS + 20));
        assert_eq!(text.len(), MAX_TEXT_CHARS, "cut at the cap");
        assert!(!text.apply(BoxKey::Type('x')), "full");
        text.apply(BoxKey::Left { word: false, extend: true });
        assert!(text.apply(BoxKey::Type('x')), "one selected, one typed");
        assert_eq!((text.len(), text.text().ends_with('x')), (MAX_TEXT_CHARS, true));
    }

    #[test]
    fn an_emoji_fills_the_last_place_but_a_cluster_that_does_not_fit_is_never_split() {
        let mut text = MarkText::new(&"e".repeat(MAX_TEXT_CHARS - 1));
        assert!(text.apply(BoxKey::Type('\u{1F600}')), "one character: the thousandth");
        assert_eq!((text.len(), text.text().ends_with('\u{1F600}')), (MAX_TEXT_CHARS, true));
        assert!(!text.apply(BoxKey::Type('x')) && !text.paste("x"), "full");
        text.apply(BoxKey::Back { word: false });
        assert!(!text.paste("\u{1F44D}\u{1F3FD}"), "a thumb and its skin tone are one cluster of two: no room for both");
        assert_eq!(text.len(), MAX_TEXT_CHARS - 1);
        assert!(text.paste("a\u{1F44D}\u{1F3FD}"), "what fits goes in, up to the cluster");
        assert_eq!((text.len(), text.text().ends_with('a')), (MAX_TEXT_CHARS, true));
    }

    #[test]
    fn a_paste_keeps_its_breaks_drops_other_controls_and_replaces_the_selection_and_blank_text_is_none() {
        let mut text = MarkText::new("one two");
        text.apply(BoxKey::Left { word: true, extend: true });
        assert_eq!(text.selected_text(), "two");
        assert!(text.paste("a\r\nb\tc\rd\u{7}"));
        assert_eq!((text.text().as_str(), text.caret()), ("one a\nbc\nd", 10));
        assert!(!text.remove_selected(), "nothing selected");
        text.apply(BoxKey::SelectAll);
        assert!(text.remove_selected() && text.is_empty());
        assert!(text.paste(" \n\t ") && text.is_blank() && !text.is_empty(), "white space alone is blank");
    }

    #[test]
    fn backspace_and_delete_take_a_cluster_a_word_with_ctrl_or_the_selection() {
        let mut text = typed("one two three");
        assert!(text.apply(BoxKey::Back { word: true }));
        assert_eq!(text.text(), "one two ");
        assert!(text.apply(BoxKey::Back { word: false }));
        assert_eq!(text.text(), "one two");
        text.place(0, false);
        assert!(text.apply(BoxKey::Forward { word: true }));
        assert_eq!(text.text(), "two");
        assert!(!text.apply(BoxKey::Back { word: false }), "nothing before the caret");
        text.apply(BoxKey::SelectAll);
        assert!(text.apply(BoxKey::Forward { word: false }) && text.is_empty());
        let mut accented = typed("ae\u{301}");
        assert!(accented.apply(BoxKey::Back { word: false }));
        assert_eq!(accented.text(), "a", "a letter and its mark are one cluster");
    }

    #[test]
    fn arrows_home_and_end_move_by_cluster_word_and_line_and_shift_carries_the_selection() {
        let mut text = typed("first line\nsecond line");
        assert!(text.apply(BoxKey::Home { extend: false }));
        assert_eq!(text.caret(), 11, "the start of the second line");
        text.apply(BoxKey::Left { word: false, extend: false });
        assert_eq!(text.caret(), 10, "back over the break");
        text.apply(BoxKey::Home { extend: true });
        assert_eq!(text.selected(), (0, 10));
        text.apply(BoxKey::Right { word: false, extend: false });
        assert_eq!((text.caret(), text.selected()), (10, (10, 10)), "Right without Shift collapses to the selection's end");
        text.apply(BoxKey::Right { word: true, extend: false });
        assert_eq!(text.caret(), 11);
        text.apply(BoxKey::End { extend: false });
        assert_eq!(text.caret(), 22);
        text.apply(BoxKey::Left { word: true, extend: true });
        assert_eq!(text.selected(), (18, 22));
        assert!(!text.apply(BoxKey::Up { extend: false }), "Up and Down are the box's");
    }
}
