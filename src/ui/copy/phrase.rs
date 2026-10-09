//! Words kept for later: a piece of copy and the values its placeholders
//! take, rendered only when drawn. State holds a phrase, never the text it
//! renders to, so the words follow the copy wherever they are shown. A
//! value is text of its own (a name, a number), another piece of copy, a
//! key or a chord written out with the copy's key names, or a whole phrase.

// -- Crate Imports --
use super::key_names::{chord_text, key_name};
use super::plural::Plural;
use super::template::fill;
use crate::config::{HotkeyChord, HotkeyKey, StepLabel};

/// Which words a phrase renders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wording {
    Fixed(&'static str),
    Counted { plural: Plural, count: usize },
}

/// One placeholder's value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhraseValue {
    /// Text that is not copy: a name, a number.
    Text(String),
    /// A piece of copy.
    Copy(&'static str),
    Key(HotkeyKey),
    Chord(HotkeyChord),
    Phrase(Box<Phrase>),
}

/// A piece of copy with its placeholders' values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phrase {
    wording: Wording,
    values: Vec<(&'static str, PhraseValue)>,
}

impl Phrase {
    /// `copy` as it stands, or with values added by `with`.
    pub fn new(copy: &'static str) -> Phrase {
        Phrase {
            wording: Wording::Fixed(copy),
            values: Vec::new(),
        }
    }

    /// The sentence `plural` picks for `count`, which fills `{count}`.
    pub fn counted(plural: Plural, count: usize) -> Phrase {
        Phrase {
            wording: Wording::Counted { plural, count },
            values: Vec::new(),
        }
    }

    /// Text of its own for the placeholder `name`.
    pub fn with(mut self, name: &'static str, text: impl Into<String>) -> Phrase {
        self.values.push((name, PhraseValue::Text(text.into())));
        self
    }

    /// A piece of copy for the placeholder `name`.
    pub fn with_copy(mut self, name: &'static str, copy: &'static str) -> Phrase {
        self.values.push((name, PhraseValue::Copy(copy)));
        self
    }

    /// A key for the placeholder `name`.
    pub fn with_key(mut self, name: &'static str, key: HotkeyKey) -> Phrase {
        self.values.push((name, PhraseValue::Key(key)));
        self
    }

    /// A chord for the placeholder `name`.
    pub fn with_chord(mut self, name: &'static str, chord: HotkeyChord) -> Phrase {
        self.values.push((name, PhraseValue::Chord(chord)));
        self
    }

    /// A phrase for the placeholder `name`.
    pub fn with_phrase(mut self, name: &'static str, phrase: Phrase) -> Phrase {
        self.values
            .push((name, PhraseValue::Phrase(Box::new(phrase))));
        self
    }

    /// The words, rendered now.
    pub fn text(&self) -> String {
        let rendered: Vec<(&str, String)> = self
            .values
            .iter()
            .map(|(name, value)| {
                let text = match value {
                    PhraseValue::Text(text) => text.clone(),
                    PhraseValue::Copy(copy) => (*copy).to_owned(),
                    PhraseValue::Key(key) => key_name(*key),
                    PhraseValue::Chord(chord) => chord_text(*chord),
                    PhraseValue::Phrase(phrase) => phrase.text(),
                };
                (*name, text)
            })
            .collect();
        let values: Vec<(&str, &str)> = rendered
            .iter()
            .map(|(name, text)| (*name, text.as_str()))
            .collect();
        match self.wording {
            Wording::Fixed(copy) => fill(copy, &values),
            Wording::Counted { plural, count } => plural.of(count, &values),
        }
    }
}

impl StepLabel for Phrase {
    fn text_length(&self) -> usize {
        let own = match self.wording {
            Wording::Fixed(copy) => copy.len(),
            Wording::Counted { plural, .. } => plural.other.len(),
        };
        own + self
            .values
            .iter()
            .map(|(name, value)| {
                name.len()
                    + match value {
                        PhraseValue::Text(text) => text.len(),
                        PhraseValue::Copy(copy) => copy.len(),
                        PhraseValue::Key(_) | PhraseValue::Chord(_) => 0,
                        PhraseValue::Phrase(phrase) => phrase.text_length(),
                    }
            })
            .sum::<usize>()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Phrase;
    use crate::config::StepLabel;
    use crate::ui::copy::Plural;

    #[test]
    fn a_phrase_weighs_its_copy_and_every_value() {
        let bare = Phrase::new("{setting} to {choice}");
        let filled = bare.clone().with("choice", "x".repeat(1000));
        assert!(bare.text_length() >= "{setting} to {choice}".len());
        assert!(filled.text_length() >= bare.text_length() + 1000);
    }

    #[test]
    fn a_phrase_renders_its_values_and_nested_phrases_when_asked() {
        let step = Phrase::new("{setting} to {choice}")
            .with_copy("setting", "Thickness")
            .with("choice", "40");
        let line = Phrase::new("Undid {step}.").with_phrase("step", step);
        assert_eq!(line.text(), "Undid Thickness to 40.");
        let skipped = Plural {
            one: "1 change was skipped.",
            other: "{count} changes were skipped.",
        };
        assert_eq!(
            Phrase::counted(skipped, 2).text(),
            "2 changes were skipped."
        );
    }
}
