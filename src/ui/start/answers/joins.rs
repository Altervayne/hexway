//! Where a query divides into what is asked about and what it is asked in:
//! the places a join (a word, an arrow or an equals sign) falls, and the lists
//! of words the catalog gives a language, with English's always joining too.

// -- Crate Imports --
use crate::locale::{Catalog, TextKey};

/// The words that join a value to the unit wanted, in the active language;
/// English's always join too, as do an arrow and an equals sign.
const INTO: TextKey = TextKey::new("answer.convert_into");
/// The joins that are not words.
const ARROWS: [&str; 3] = ["->", "\u{2192}", "="];

/// A place the query divides: the text before a join, the join as typed, and
/// the text after it.
pub(super) struct Place<'a> {
    pub(super) left: &'a str,
    pub(super) join: &'a str,
    pub(super) right: &'a str,
}

/// Every place a join could fall in `text` (already spaced), overlapping ones
/// included: in "10 in in cm" the second "in" joins. A join with nothing
/// after it divides nothing.
pub(super) fn places<'a>(text: &'a str, catalog: &Catalog) -> Vec<Place<'a>> {
    let lower = text.to_ascii_lowercase();
    let mut joins: Vec<String> = ARROWS.iter().map(|arrow| (*arrow).to_owned()).collect();
    joins.extend(
        words(catalog, INTO)
            .into_iter()
            .map(|word| format!(" {word} ")),
    );
    let mut found = Vec::new();
    for join in &joins {
        for at in 0..lower.len() {
            if !lower.is_char_boundary(at) || !lower[at..].starts_with(join.as_str()) {
                continue;
            }
            let right = text[at + join.len()..].trim();
            if !right.is_empty() {
                found.push(Place {
                    left: &text[..at],
                    join: text[at..at + join.len()].trim(),
                    right,
                });
            }
        }
    }
    found
}

/// The words `key` lists, in `catalog`'s language and in English, lower case
/// and trimmed.
pub(super) fn words(catalog: &Catalog, key: TextKey) -> Vec<String> {
    [catalog, Catalog::english()]
        .into_iter()
        .flat_map(|language| language.text(key).split(','))
        .map(|word| word.trim().to_ascii_lowercase())
        .filter(|word| !word.is_empty())
        .collect()
}

/// The word that stands for an equals sign in an echo.
pub(super) fn equals_word(catalog: &Catalog) -> &str {
    catalog.text(INTO).split(',').next().unwrap_or_default().trim()
}
