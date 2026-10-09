//! Words kept for later: a catalog key and the values its placeholders take,
//! rendered only when drawn, in the language active then. State holds a
//! phrase, never the text it renders to, so the words follow a language
//! change wherever they are shown. A value is text of its own (a name, a
//! number), another piece of catalog text, a key or a chord written out with
//! the catalog's key names, or a whole phrase.

// -- Crate Imports --
use super::key_names::{chord_text, key_name};
use crate::config::{HotkeyChord, HotkeyKey, StepLabel};
use crate::locale::{Catalog, PluralKey, TemplateKey, TextKey};

/// Which catalog entry a phrase renders, or text of its own: a name that
/// stands where a phrase may.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Wording {
    Verbatim(String),
    Text(TextKey),
    Template(&'static str),
    Counted { key: &'static str, count: usize },
}

/// A key a phrase can be made from.
pub trait PhraseKey {
    fn wording(self) -> Phrase;
}

impl PhraseKey for TextKey {
    fn wording(self) -> Phrase {
        Phrase::from_wording(Wording::Text(self), &[])
    }
}

impl<const N: usize> PhraseKey for TemplateKey<N> {
    fn wording(self) -> Phrase {
        Phrase::from_wording(Wording::Template(self.key()), &self.names())
    }
}

/// One placeholder's value.
#[derive(Clone, Debug, PartialEq, Eq)]
enum PhraseValue {
    /// Text that is not catalog text: a name, a number.
    Text(String),
    /// A number written with a point, shown with the language's decimal mark.
    Decimal(String),
    Copy(TextKey),
    Key(HotkeyKey),
    Chord(HotkeyChord),
    Phrase(Box<Phrase>),
}

/// A catalog key with its placeholders' values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phrase {
    wording: Wording,
    /// The placeholders its key declares: a value for any other name is a
    /// mistake, caught where the phrase is made.
    declared: Vec<&'static str>,
    values: Vec<(&'static str, PhraseValue)>,
}

impl Phrase {
    /// `key` as it stands, or with values added by `with`.
    pub fn new(key: impl PhraseKey) -> Phrase {
        key.wording()
    }

    /// The form `key` takes for `count`, which fills `{count}`.
    pub fn counted<const N: usize>(key: PluralKey<N>, count: usize) -> Phrase {
        Phrase::from_wording(
            Wording::Counted {
                key: key.key(),
                count,
            },
            &key.names(),
        )
    }

    /// Text that is not catalog text, such as a name, standing as a phrase.
    pub fn verbatim(text: impl Into<String>) -> Phrase {
        Phrase::from_wording(Wording::Verbatim(text.into()), &[])
    }

    fn from_wording(wording: Wording, declared: &[&'static str]) -> Phrase {
        Phrase {
            wording,
            declared: declared.to_vec(),
            values: Vec::new(),
        }
    }

    /// `value` for the placeholder `name`, which the key must declare.
    fn value(mut self, name: &'static str, value: PhraseValue) -> Phrase {
        debug_assert!(
            self.declared.contains(&name),
            "{:?} declares no {{{name}}}",
            self.wording
        );
        self.values.push((name, value));
        self
    }

    /// Text of its own for the placeholder `name`.
    pub fn with(self, name: &'static str, text: impl Into<String>) -> Phrase {
        self.value(name, PhraseValue::Text(text.into()))
    }

    /// A number written with a point for the placeholder `name`, shown with
    /// the decimal mark of the language it renders in.
    pub fn with_decimal(self, name: &'static str, written_with_point: String) -> Phrase {
        self.value(name, PhraseValue::Decimal(written_with_point))
    }

    /// A piece of catalog text for the placeholder `name`.
    pub fn with_copy(self, name: &'static str, copy: TextKey) -> Phrase {
        self.value(name, PhraseValue::Copy(copy))
    }

    /// A key for the placeholder `name`.
    pub fn with_key(self, name: &'static str, key: HotkeyKey) -> Phrase {
        self.value(name, PhraseValue::Key(key))
    }

    /// A chord for the placeholder `name`.
    pub fn with_chord(self, name: &'static str, chord: HotkeyChord) -> Phrase {
        self.value(name, PhraseValue::Chord(chord))
    }

    /// A phrase for the placeholder `name`.
    pub fn with_phrase(self, name: &'static str, phrase: Phrase) -> Phrase {
        self.value(name, PhraseValue::Phrase(Box::new(phrase)))
    }

    /// The text of its own the placeholder `name` takes, if it takes one.
    pub fn text_value(&self, name: &str) -> Option<&str> {
        self.values.iter().find_map(|(held, value)| match value {
            PhraseValue::Text(text) if *held == name => Some(text.as_str()),
            _ => None,
        })
    }

    /// The same words with `text` for the placeholder `name`: a name trimmed
    /// to fit, the sentence around it kept.
    pub fn with_text_value(&self, name: &str, text: &str) -> Phrase {
        let mut phrase = self.clone();
        for (held, value) in &mut phrase.values {
            if *held == name {
                *value = PhraseValue::Text(text.to_owned());
            }
        }
        phrase
    }

    /// The words in `catalog`'s language.
    pub fn render(&self, catalog: &Catalog) -> String {
        let rendered: Vec<(&str, String)> = self
            .values
            .iter()
            .map(|(name, value)| {
                let text = match value {
                    PhraseValue::Text(text) => text.clone(),
                    PhraseValue::Decimal(number) => catalog.decimal_text(number),
                    PhraseValue::Copy(copy) => catalog.text(*copy).to_owned(),
                    PhraseValue::Key(key) => key_name(*key, catalog),
                    PhraseValue::Chord(chord) => chord_text(*chord, catalog),
                    PhraseValue::Phrase(phrase) => phrase.render(catalog),
                };
                (*name, text)
            })
            .collect();
        let values: Vec<(&str, &str)> = rendered
            .iter()
            .map(|(name, text)| (*name, text.as_str()))
            .collect();
        match &self.wording {
            Wording::Verbatim(text) => text.clone(),
            Wording::Text(key) => catalog.text(*key).to_owned(),
            Wording::Template(key) => catalog.fill_named(key, &values),
            Wording::Counted { key, count } => catalog.count_named(key, *count, &values),
        }
    }
}

/// No words at all.
impl Default for Phrase {
    fn default() -> Phrase {
        Phrase::verbatim(String::new())
    }
}

impl StepLabel for Phrase {
    fn text_length(&self) -> usize {
        let own = match &self.wording {
            Wording::Verbatim(text) => text.len(),
            Wording::Text(key) => key.key().len(),
            Wording::Template(key) | Wording::Counted { key, .. } => key.len(),
        };
        own + self
            .values
            .iter()
            .map(|(name, value)| {
                name.len()
                    + match value {
                        PhraseValue::Text(text) | PhraseValue::Decimal(text) => text.len(),
                        PhraseValue::Copy(copy) => copy.key().len(),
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
    use super::{Phrase, StepLabel};
    use crate::config::HotkeyChord;
    use crate::locale::{Catalog, PluralKey, TemplateKey, TextKey};

    const CONFIRM_YES: TemplateKey<1> = TemplateKey::new("common.confirm_yes", ["verb"]);
    const CANCEL: TextKey = TextKey::new("common.cancel");
    const RESULTS: PluralKey<0> = PluralKey::new("start.results.count", []);
    const HELD_BY_START: TemplateKey<1> =
        TemplateKey::new("settings.hotkey.held_by_start", ["chord"]);
    const SECONDS: TemplateKey<1> = TemplateKey::new("common.seconds", ["value"]);
    const SENTENCES: TemplateKey<2> = TemplateKey::new("common.sentences", ["first", "next"]);

    fn french() -> &'static Catalog {
        Catalog::bundled("fr").expect("bundled")
    }

    #[test]
    fn a_phrase_renders_in_the_language_it_is_drawn_in() {
        let accept = Phrase::new(CONFIRM_YES).with_copy("verb", CANCEL);
        assert_eq!(accept.render(Catalog::english()), "Enter: Cancel");
        assert_eq!(accept.render(french()), "Entr\u{e9}e\u{a0}: Annuler");
        let chord = Phrase::new(HELD_BY_START).with_chord("chord", HotkeyChord::DEFAULT);
        assert_eq!(
            chord.render(Catalog::english()),
            "Ctrl+Shift+Space already opens Start."
        );
        assert!(chord.render(french()).starts_with("Ctrl+Maj+Espace"));
        let time = Phrase::new(SECONDS).with_decimal("value", "1.5".to_owned());
        assert_eq!(time.render(Catalog::english()), "1.5 s");
        assert_eq!(time.render(french()), "1,5\u{a0}s");
    }

    #[test]
    fn counts_nested_phrases_and_names_render_whole() {
        let results = Phrase::counted(RESULTS, 3);
        assert_eq!(results.render(Catalog::english()), "3 results");
        assert_eq!(
            Phrase::counted(RESULTS, 1).render(Catalog::english()),
            "1 result"
        );
        let both = Phrase::new(SENTENCES)
            .with_phrase("first", Phrase::verbatim("Saved."))
            .with_phrase("next", results);
        assert_eq!(both.render(Catalog::english()), "Saved. 3 results");
        let name = Phrase::new(CONFIRM_YES).with("verb", "Work");
        assert_eq!(name.text_value("verb"), Some("Work"));
        let trimmed = name.with_text_value("verb", "W\u{2026}");
        assert_eq!(trimmed.render(Catalog::english()), "Enter: W\u{2026}");
    }

    #[test]
    fn a_phrase_weighs_its_key_and_its_values() {
        assert_eq!(Phrase::verbatim("abc").text_length(), 3);
        assert_eq!(Phrase::default().text_length(), 0);
        let named = Phrase::new(CONFIRM_YES).with("verb", "Work");
        assert_eq!(
            named.text_length(),
            "common.confirm_yes".len() + "verb".len() + "Work".len()
        );
        let nested = Phrase::new(SENTENCES)
            .with_phrase("first", Phrase::verbatim("ab"))
            .with_copy("next", CANCEL);
        assert_eq!(
            nested.text_length(),
            "common.sentences".len() + "first".len() + 2 + "next".len() + "common.cancel".len()
        );
    }
}
