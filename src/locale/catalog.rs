//! A language's text, looked up by key. Each bundled catalog is read once, on
//! first use, and kept for the run; another language is merged over English
//! as it loads, so every key is present and a lookup never falls back. The
//! active catalog is a `&'static Catalog` the application hands down to
//! whatever shows text, never a process-wide setting, so tests can draw in
//! any language side by side.

// -- Std Imports --
use std::sync::OnceLock;

// -- Crate Imports --
use super::bundled::{BUNDLED, PSEUDO_TAG};
use super::catalog_build::{COUNT, build_catalog};
use super::keys::{AccessKey, PluralKey, TemplateKey, TextKey};
use super::number::format_integer;
use super::plural_rule::{Category, PluralRule};
use super::pseudo::pseudo_catalog;
use super::template::Template;

/// How a catalog groups the thousands of a number in a sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grouping {
    None,
    Comma,
    Space,
}

/// Whether a catalog binds `: ; ! ?` and counts with no-break spaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spacing {
    Plain,
    French,
}

/// A key's value: one template, or one per count form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Value {
    Single(Template),
    /// The forms and the rule they were written for: an entry merged from
    /// another language keeps that language's rule.
    Counted {
        forms: Vec<(Category, Template)>,
        exact: Vec<(u64, Template)>,
        rule: PluralRule,
    },
}

/// One key and its value.
#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub key: String,
    pub value: Value,
}

/// One language's text and number conventions.
#[derive(Debug)]
pub struct Catalog {
    pub(super) language: String,
    pub(super) name: String,
    pub(super) plural: PluralRule,
    pub(super) decimal: char,
    pub(super) group: Grouping,
    pub(super) spacing: Spacing,
    pub(super) fallback: Option<String>,
    /// Sorted by key.
    pub(super) entries: Vec<Entry>,
}

/// Every bundled catalog once read, in `BUNDLED` order, then the pseudo one.
static LOADED: [OnceLock<Option<Catalog>>; BUNDLED.len() + 1] =
    [const { OnceLock::new() }; BUNDLED.len() + 1];

impl Catalog {
    /// The English catalog, which every other one is merged over.
    pub fn english() -> &'static Catalog {
        Catalog::bundled("en").expect("the English catalog is bundled and reads")
    }

    /// The bundled catalog for `tag`, read on first use. The pseudo-locale is
    /// one of them, generated from English.
    pub fn bundled(tag: &str) -> Option<&'static Catalog> {
        if tag.eq_ignore_ascii_case(PSEUDO_TAG) {
            return LOADED[BUNDLED.len()]
                .get_or_init(|| Some(pseudo_catalog(Catalog::english())))
                .as_ref();
        }
        let index = BUNDLED
            .iter()
            .position(|(bundled, _)| bundled.eq_ignore_ascii_case(tag))?;
        LOADED[index]
            .get_or_init(|| {
                let (tag, source) = BUNDLED[index];
                let fallback = (tag != "en").then(Catalog::english);
                let (catalog, _) = build_catalog(source, fallback);
                // A catalog is its own language, over English only.
                let catalog = catalog.filter(|catalog| {
                    catalog.tag() == tag
                        && catalog.fallback.as_deref().is_none_or(|over| over == "en")
                });
                if catalog.is_none() {
                    eprintln!("hexway: the {tag} catalog's header does not read; using English");
                }
                catalog
            })
            .as_ref()
    }

    pub fn tag(&self) -> &str {
        &self.language
    }

    /// The language's own name for itself.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn decimal(&self) -> char {
        self.decimal
    }

    pub(super) fn entry(&self, key: &str) -> Option<&Entry> {
        self.entries
            .binary_search_by(|entry| entry.key.as_str().cmp(key))
            .ok()
            .map(|index| &self.entries[index])
    }

    /// A piece of text with no placeholder. A key the catalog lacks shows
    /// as its own name.
    pub fn text(&self, key: TextKey) -> &str {
        match self.entry(key.key()).map(|entry| &entry.value) {
            Some(Value::Single(template)) => template.plain().unwrap_or(key.key()),
            _ => key.key(),
        }
    }

    /// A menu label as the catalog writes it, its access key marked with
    /// `&`: only `AccessLabel` reads it, so the mark never draws. A key the
    /// catalog lacks shows as its own name.
    pub fn marked_label(&self, key: AccessKey) -> &str {
        match self.entry(key.key()).map(|entry| &entry.value) {
            Some(Value::Single(template)) => template.plain().unwrap_or(key.key()),
            _ => key.key(),
        }
    }

    /// A sentence with its placeholders filled in the key's declared order.
    pub fn fill<const N: usize>(&self, key: TemplateKey<N>, values: [&str; N]) -> String {
        let named: Vec<(&str, &str)> = key.names().into_iter().zip(values).collect();
        self.fill_named(key.key(), &named)
    }

    /// The form `count` takes, with `{count}` and the other placeholders
    /// filled in the key's declared order.
    pub fn count<const N: usize>(
        &self,
        key: PluralKey<N>,
        count: usize,
        values: [&str; N],
    ) -> String {
        let named: Vec<(&str, &str)> = key.names().into_iter().zip(values).collect();
        self.count_named(key.key(), count, &named)
    }

    /// A sentence with its placeholders filled by name.
    pub fn fill_named(&self, key: &str, values: &[(&str, &str)]) -> String {
        match self.entry(key).map(|entry| &entry.value) {
            Some(Value::Single(template)) => render(template, values, None),
            Some(Value::Counted { .. }) => self.count_named(key, 0, values),
            None => key.to_owned(),
        }
    }

    /// The form `count` takes, filled by name.
    pub fn count_named(&self, key: &str, count: usize, values: &[(&str, &str)]) -> String {
        let Some(entry) = self.entry(key) else {
            return key.to_owned();
        };
        let formatted = format_integer(count as u64, self.group);
        match &entry.value {
            Value::Single(template) => render(template, values, Some(&formatted)),
            Value::Counted { forms, exact, rule } => {
                let number = count as u64;
                let category = rule.category(number);
                let template = exact
                    .iter()
                    .find(|(exact, _)| *exact == number)
                    .map(|(_, template)| template)
                    .or_else(|| {
                        forms
                            .iter()
                            .find(|(form, _)| *form == category)
                            .map(|(_, template)| template)
                    });
                match template {
                    Some(template) => render(template, values, Some(&formatted)),
                    None => key.to_owned(),
                }
            }
        }
    }

    /// Every key, sorted, for the tests that walk a whole catalog.
    #[cfg(test)]
    pub(super) fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|entry| entry.key.as_str())
    }

    /// Every character any value holds, for the tests of case and glyphs.
    #[cfg(test)]
    pub fn every_character(&self) -> Vec<char> {
        let mut characters: Vec<char> = self
            .every_text()
            .into_iter()
            .flat_map(|(_, text)| text.chars().collect::<Vec<_>>())
            .collect();
        characters.sort_unstable();
        characters.dedup();
        characters
    }

    /// Every form of every key, with its placeholders as written, for the
    /// tests that measure or scan text.
    #[cfg(test)]
    pub fn every_text(&self) -> Vec<(&str, String)> {
        let as_written = |template: &Template| template.render(|_| None);
        self.entries
            .iter()
            .flat_map(|entry| {
                let texts: Vec<String> = match &entry.value {
                    Value::Single(template) => vec![as_written(template)],
                    Value::Counted { forms, exact, .. } => forms
                        .iter()
                        .map(|(_, template)| as_written(template))
                        .chain(exact.iter().map(|(_, template)| as_written(template)))
                        .collect(),
                };
                texts.into_iter().map(|text| (entry.key.as_str(), text))
            })
            .collect()
    }
}

fn render(template: &Template, values: &[(&str, &str)], count: Option<&str>) -> String {
    template.render(|name| {
        if name == COUNT && count.is_some() {
            return count;
        }
        values
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| *value)
    })
}
