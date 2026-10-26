//! The pseudo-locale: English with every letter accented, grown to the length
//! a longer language reaches, and bracketed so a cut end shows. It is
//! generated at load, never a file, so it cannot go stale. Text in a fixed
//! slot is only accented: its budget is proven against the real catalogs.

// -- Crate Imports --
use super::bundled::PSEUDO_TAG;
use super::catalog::{Catalog, Entry, Grouping, Spacing};
use super::plural_rule::PluralRule;
use super::template::{Piece, Template};

/// Keys whose text sits in a fixed slot or is read as grammar, as an access
/// key written after its label is.
const ACCENT_ONLY_PREFIXES: [&str; 5] = ["clock.", "telemetry.", "start_button.", "answer.", "winx."];

/// The filler a grown text ends with, cycled.
const FILLER: [char; 6] = ['\u{e0}', '\u{e9}', '\u{ee}', '\u{f6}', '\u{fb}', '\u{e7}'];

/// The pseudo catalog over `english`.
pub(super) fn pseudo_catalog(english: &Catalog) -> Catalog {
    let entries = english
        .entries
        .iter()
        .map(|entry| {
            let grow = !ACCENT_ONLY_PREFIXES
                .iter()
                .any(|prefix| entry.key.starts_with(prefix));
            let change = |template: &Template| pseudo_template(template, grow);
            Entry {
                key: entry.key.clone(),
                value: entry.value.map(change),
            }
        })
        .collect();
    Catalog {
        language: PSEUDO_TAG.to_owned(),
        name: "Pseudo".to_owned(),
        plural: PluralRule::OneWithZero,
        decimal: ',',
        group: Grouping::Space,
        spacing: Spacing::French,
        fallback: None,
        entries,
    }
}

fn pseudo_template(template: &Template, grow: bool) -> Template {
    let mut pieces: Vec<Piece> = template
        .pieces()
        .iter()
        .map(|piece| match piece {
            Piece::Literal(text) => Piece::Literal(text.chars().map(accented).collect()),
            Piece::Slot(name) => Piece::Slot(name),
        })
        .collect();
    if grow {
        let length: usize = template
            .pieces()
            .iter()
            .map(|piece| match piece {
                Piece::Literal(text) => text.chars().count(),
                Piece::Slot(_) => 0,
            })
            .sum();
        pieces.insert(0, Piece::Literal("[".to_owned()));
        pieces.push(Piece::Literal(format!(
            "{}]",
            filler(grown_length(length) - length)
        )));
    }
    Template::from_pieces(pieces).with_french_spacing()
}

/// The length a text of `length` characters grows to: short labels grow the
/// most, as they do in real translations.
fn grown_length(length: usize) -> usize {
    let tenths = match length {
        0..=6 => 20,
        7..=12 => 17,
        13..=24 => 15,
        _ => 14,
    };
    (length * tenths).div_ceil(10)
}

/// `count` filler letters: the first word bound to the text by a no-break
/// space, the rest in words of six that wrap like real ones.
fn filler(count: usize) -> String {
    if count == 0 {
        return String::new();
    }
    let mut text = String::from('\u{a0}');
    for index in 0..count {
        if index > 0 && index % 6 == 0 {
            text.push(' ');
        }
        text.push(FILLER[index % FILLER.len()]);
    }
    text
}

fn accented(character: char) -> char {
    match character {
        'a' => '\u{e5}',
        'c' => '\u{e7}',
        'e' => '\u{e9}',
        'i' => '\u{ee}',
        'o' => '\u{f6}',
        'u' => '\u{fc}',
        'y' => '\u{fd}',
        'A' => '\u{c5}',
        'C' => '\u{c7}',
        'E' => '\u{c9}',
        'I' => '\u{ce}',
        'O' => '\u{d6}',
        'U' => '\u{dc}',
        'Y' => '\u{dd}',
        other => other,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{grown_length, pseudo_template};
    use crate::locale::template::Template;

    #[test]
    fn short_text_grows_most_and_every_letter_with_a_twin_is_accented() {
        assert_eq!(grown_length(4), 8);
        assert_eq!(grown_length(10), 17);
        assert_eq!(grown_length(40), 56);
        let template = Template::parse("Run {name}?").expect("reads");
        let text = pseudo_template(&template, true).render(|_| Some("x"));
        assert!(text.starts_with("[R\u{fc}n x?"), "{text}");
        assert!(text.ends_with(']'));
        // The brackets, the value, the no-break space, and the grown words.
        assert_eq!(
            text.chars().count(),
            2 + 1 + 1 + grown_length("Run ?".len())
        );
    }

    #[test]
    fn fixed_slot_text_is_only_accented() {
        let template = Template::parse("Mon").expect("reads");
        assert_eq!(pseudo_template(&template, false).plain(), Some("M\u{f6}n"));
    }
}
