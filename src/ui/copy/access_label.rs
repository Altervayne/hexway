//! A menu label with its access key, as a `[winx]` catalog entry writes it:
//! `&` before the letter that answers the key, `&&` for an ampersand. A key
//! whose letter the label lacks is written after the label, set off by a
//! space, and is never drawn. Parsed once when the rows are built. A key
//! answers its own letter in either case; an accented letter is a key apart
//! from the plain one, as in Windows' French menu, where an accented a and a
//! plain t, an accented e and a plain E, each answer a different row.

// -- Crate Imports --
use crate::locale::{AccessKey, Catalog};

/// An access key: its letter, and its place among the label's characters
/// when the label shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Access {
    pub letter: char,
    pub at: Option<usize>,
}

impl Access {
    /// Whether typing `typed` answers the key: the same letter in either
    /// case, its accent and all.
    pub fn answers(self, typed: char) -> bool {
        self.letter.to_lowercase().eq(typed.to_lowercase())
    }
}

/// A label's text and its access key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccessLabel {
    text: String,
    access: Option<Access>,
}

impl AccessLabel {
    /// Read `marked`: the first `&` before a character marks the key; a
    /// second one is left as text, as `&&` is.
    pub fn parse(marked: &str) -> AccessLabel {
        let mut text = String::with_capacity(marked.len());
        let mut access = None;
        let mut characters = marked.chars().peekable();
        while let Some(character) = characters.next() {
            match (character, characters.peek().copied()) {
                ('&', Some('&')) => {
                    characters.next();
                    text.push('&');
                }
                ('&', Some(letter)) if access.is_none() && letter != ' ' => {
                    access = Some(Access { letter, at: Some(text.chars().count()) });
                }
                _ => text.push(character),
            }
        }
        // A key written after the label, set off by a space, is not drawn.
        if let Some(Access { letter, at: Some(at) }) = access {
            let count = text.chars().count();
            if at + 1 == count && text.chars().rev().nth(1) == Some(' ') {
                text = text.chars().take(count - 2).collect();
                access = Some(Access { letter, at: None });
            }
        }
        AccessLabel { text, access }
    }

    /// The label as it draws.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The key, as a row carries it: its letter, and where its underline goes.
    pub fn access(&self) -> Option<Access> {
        self.access
    }
}

impl Catalog {
    /// The label of `key`, its access key read from its mark.
    pub fn access_label(&self, key: AccessKey) -> AccessLabel {
        AccessLabel::parse(self.marked_label(key))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Access, AccessLabel};

    fn key(letter: char, at: Option<usize>) -> Option<Access> {
        Some(Access { letter, at })
    }

    #[test]
    fn a_mark_names_the_key_and_its_place_and_never_draws() {
        let label = AccessLabel::parse("Device &Manager");
        assert_eq!((label.text(), label.access()), ("Device Manager", key('M', Some(7))));
        let access = label.access().expect("a key");
        assert!(access.answers('m') && access.answers('M') && !access.answers('n'));
        let doubled = AccessLabel::parse("Fish && &Chips");
        assert_eq!((doubled.text(), doubled.access()), ("Fish & Chips", key('C', Some(7))));
        let none = AccessLabel::parse("Plain");
        assert_eq!((none.text(), none.access()), ("Plain", None));
    }

    #[test]
    fn a_key_the_label_lacks_is_written_after_it_and_never_drawn() {
        let label = AccessLabel::parse("Fish and chips &F");
        assert_eq!((label.text(), label.access()), ("Fish and chips", key('F', None)));
        let word = AccessLabel::parse("&Run");
        assert_eq!((word.text(), word.access()), ("Run", key('R', Some(0))), "a mark that starts a word draws");
    }

    #[test]
    fn a_key_answers_its_own_letter_in_either_case_and_never_another_accent() {
        let task_manager = AccessLabel::parse("Gestionnaire des t&\u{e2}ches").access().expect("a key");
        assert_eq!(task_manager.letter, '\u{e2}');
        assert!(task_manager.answers('\u{e2}') && task_manager.answers('\u{c2}'), "a^ in either case");
        assert!(!task_manager.answers('a'), "a plain a is another key");
        let run = AccessLabel::parse("Ex&\u{e9}cuter").access().expect("a key");
        assert!(run.answers('\u{c9}') && run.answers('\u{e9}'), "e' in either case");
        assert!(!run.answers('e') && !run.answers('E'), "a plain e is the Explorer's");
    }
}
