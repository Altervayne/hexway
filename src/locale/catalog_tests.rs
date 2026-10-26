//! What makes adding a language safe: every bundled catalog reads cleanly,
//! holds exactly English's keys with English's placeholders and complete count
//! forms, keeps the character rule (Windows' own words in `[winx]` keep
//! Windows' apostrophe), and English names every placeholder in
//! its note. Lookups pick the right form in each language, and a key that does
//! not match English falls back whole.

// -- Crate Imports --
use super::bundled::{BUNDLED, PSEUDO_TAG};
use super::catalog::{Catalog, Value};
use super::catalog_build::{CatalogProblems, build_catalog};
use super::catalog_read::{RawEntry, note_above, read_catalog};
use super::keys::{PluralKey, TemplateKey, TextKey};
use super::template::{Piece, Template, UNITS};

/// Build each bundled catalog fresh, with what it did not use.
fn every_catalog() -> Vec<(&'static str, &'static str, Option<Catalog>, CatalogProblems)> {
    BUNDLED
        .iter()
        .map(|(tag, source)| {
            let fallback = (*tag != "en").then(Catalog::english);
            let (catalog, problems) = build_catalog(source, fallback);
            (*tag, *source, catalog, problems)
        })
        .collect()
}

#[test]
fn every_catalog_reads_without_a_fault() {
    for (tag, _, catalog, problems) in every_catalog() {
        assert!(
            problems.reading.is_empty(),
            "{tag}: {:#?}",
            problems.reading
        );
        let catalog = catalog.unwrap_or_else(|| panic!("{tag}: the header does not read"));
        assert_eq!(
            catalog.tag(),
            tag,
            "{tag}: the header names another language"
        );
        if let Some(fallback) = &catalog.fallback {
            assert!(
                BUNDLED.iter().any(|(bundled, _)| bundled == fallback) && fallback != tag,
                "{tag}: falls back to {fallback}"
            );
        }
    }
}

#[test]
fn every_catalog_has_exactly_the_english_keys() {
    let english: Vec<&str> = Catalog::english().keys().collect();
    for (tag, _, catalog, problems) in every_catalog() {
        assert!(
            problems.merging.is_empty(),
            "{tag}: {:#?}",
            problems.merging
        );
        let keys: Vec<&str> = catalog.as_ref().expect("reads").keys().collect();
        assert_eq!(keys, english, "{tag}");
    }
}

#[test]
fn every_catalog_keeps_the_character_rule() {
    for (tag, source, _, _) in every_catalog() {
        let mut windows_words = false;
        for (index, line) in source.lines().enumerate() {
            if line.starts_with('[') {
                windows_words = line.trim() == "[winx]";
            }
            for character in line.chars() {
                // Windows' own words keep Windows' apostrophe.
                let windows_apostrophe = windows_words && character == '\u{2019}';
                assert!(
                    is_allowed_character(character) || windows_apostrophe,
                    "locales/{tag}.txt line {}: U+{:04X} is outside the character rule",
                    index + 1,
                    character as u32
                );
            }
        }
    }
}

/// Printable ASCII, a precomposed letter, or an AZERTY symbol. No typographic
/// dashes, quotes, ellipses or invisible spaces.
fn is_allowed_character(character: char) -> bool {
    (' '..='~').contains(&character)
        || (character.is_alphabetic() && !super::fold::is_combining_mark(character))
        || matches!(
            character,
            '\u{b0}' | '\u{b2}' | '\u{a3}' | '\u{a4}' | '\u{b5}' | '\u{a7}' | '\u{a8}' | '\u{20ac}'
        )
}

#[test]
fn english_notes_name_every_placeholder() {
    let (raw, _) = read_catalog(BUNDLED[0].1);
    for entry in &Catalog::english().entries {
        let lines: Vec<&RawEntry> = raw
            .entries
            .iter()
            .filter(|line| line.key == entry.key)
            .collect();
        let notes: Vec<&str> = lines
            .iter()
            .flat_map(|line| note_above(BUNDLED[0].1, line.line))
            .collect();
        let placeholders = match &entry.value {
            Value::Single(template) => template.placeholders(),
            Value::Counted { forms, .. } => {
                let mut names = forms
                    .first()
                    .map(|(_, template)| template.placeholders())
                    .unwrap_or_default();
                if !names.contains(&"count") {
                    names.push("count");
                }
                names
            }
        };
        for name in placeholders {
            let named = format!("{{{name}}}");
            assert!(
                notes.iter().any(|line| line.contains(&named)),
                "en {}: the note does not say what {named} holds",
                entry.key
            );
        }
    }
}

#[test]
fn the_language_row_offers_every_bundled_catalog() {
    for (index, (tag, _)) in BUNDLED.iter().enumerate() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        assert!(!catalog.name().is_empty(), "{tag} has no name");
        assert!(
            BUNDLED[index + 1..].iter().all(|(other, _)| other != tag),
            "{tag} twice"
        );
        assert_ne!(*tag, PSEUDO_TAG);
    }
}

// ###########
// # Lookups #
// ###########

const SOURCE_EN: &str = "[catalog]\nlanguage = en\nname = English\nplural = one\ndecimal = .\n\n[menu]\n# Row. {count}: windows.\nclose_all[one] = Close the window\nclose_all[other] = Close all {count} windows\n# Title. {name}: a routine.\nrun = Run {name}?\nopen = Open\n";
const SOURCE_FR: &str = "[catalog]\nlanguage = fr\nname = Fran\u{e7}ais\nplural = one_with_zero\ndecimal = ,\ngroup = space\nspacing = french\n\n[menu]\nclose_all[=0] = Aucune fen\u{ea}tre\nclose_all[=1] = Fermer la fen\u{ea}tre\nclose_all[one] = Fermer {count} fen\u{ea}tre\nclose_all[other] = Fermer les {count} fen\u{ea}tres\nrun = Lancer {title} ?\nopen = Ouvrir\n";

const CLOSE_ALL: PluralKey<0> = PluralKey::new("menu.close_all", []);
const RUN: TemplateKey<1> = TemplateKey::new("menu.run", ["name"]);
const OPEN: TextKey = TextKey::new("menu.open");

fn sample_catalogs() -> (Catalog, Catalog) {
    let english = build_catalog(SOURCE_EN, None).0.expect("reads");
    let french = build_catalog(SOURCE_FR, Some(&english)).0.expect("reads");
    (english, french)
}

#[test]
fn a_count_picks_its_form_by_the_language_rule_and_exact_forms_win() {
    let (english, french) = sample_catalogs();
    assert_eq!(english.count(CLOSE_ALL, 1, []), "Close the window");
    assert_eq!(english.count(CLOSE_ALL, 0, []), "Close all 0 windows");
    assert_eq!(french.count(CLOSE_ALL, 0, []), "Aucune fen\u{ea}tre");
    assert_eq!(french.count(CLOSE_ALL, 1, []), "Fermer la fen\u{ea}tre");
    // The count binds to its noun, and groups its thousands.
    assert_eq!(
        french.count(CLOSE_ALL, 2, []),
        "Fermer les 2\u{a0}fen\u{ea}tres"
    );
    assert_eq!(
        french.count(CLOSE_ALL, 1500, []),
        "Fermer les 1\u{a0}500\u{a0}fen\u{ea}tres"
    );
}

#[test]
fn a_key_unlike_english_falls_back_whole_and_static_text_is_borrowed() {
    let (english, french) = sample_catalogs();
    assert_eq!(english.fill(RUN, ["Start work"]), "Run Start work?");
    // The French line names {title}, not {name}: English is used for it.
    assert_eq!(french.fill(RUN, ["Start work"]), "Run Start work?");
    assert_eq!(french.text(OPEN), "Ouvrir");
    assert_eq!(french.text(TextKey::new("menu.missing")), "menu.missing");
}

#[test]
fn a_count_merged_from_english_keeps_english_rule() {
    let english = build_catalog(SOURCE_EN, None).0.expect("reads");
    let source = "[catalog]\nlanguage = fr\nname = F\nplural = one_with_zero\ndecimal = ,\n[menu]\nopen = Ouvrir\n";
    let french = build_catalog(source, Some(&english)).0.expect("reads");
    // French counts 0 as "one"; the English lines it shows count it as many.
    assert_eq!(french.count(CLOSE_ALL, 0, []), "Close all 0 windows");
    assert_eq!(french.count(CLOSE_ALL, 1, []), "Close the window");
    let pseudo = Catalog::bundled(PSEUDO_TAG).expect("generated");
    const WINDOWS: PluralKey<0> = PluralKey::new("start.tile.windows", []);
    let zero = pseudo.count(WINDOWS, 0, []);
    assert_eq!(zero.replace('0', "2"), pseudo.count(WINDOWS, 2, []));
}

#[test]
fn french_spacing_is_made_in_memory_from_plain_spaces() {
    let english = build_catalog(SOURCE_EN, None).0.expect("reads");
    let source = "[catalog]\nlanguage = fr\nname = F\nplural = one_with_zero\ndecimal = ,\nspacing = french\n[menu]\nrun = Lancer {name} ?\n";
    let french = build_catalog(source, Some(&english)).0.expect("reads");
    assert_eq!(french.fill(RUN, ["x"]), "Lancer x\u{a0}?");
}

#[test]
fn the_pseudo_locale_covers_every_english_key() {
    let pseudo = Catalog::bundled(PSEUDO_TAG).expect("generated");
    let english: Vec<&str> = Catalog::english().keys().collect();
    assert_eq!(pseudo.keys().collect::<Vec<_>>(), english);
    assert_eq!(pseudo.decimal(), ',');
}

#[test]
fn every_french_unit_after_a_number_stays_beside_it() {
    let french = Catalog::bundled("fr").expect("bundled");
    for entry in &french.entries {
        let templates: Vec<&Template> = match &entry.value {
            Value::Single(template) => vec![template],
            Value::Counted { forms, exact, .. } => forms
                .iter()
                .map(|(_, template)| template)
                .chain(exact.iter().map(|(_, template)| template))
                .collect(),
        };
        for template in templates {
            for pair in template.pieces().windows(2) {
                let [Piece::Slot(name), Piece::Literal(text)] = pair else {
                    continue;
                };
                let rest = text.strip_prefix(' ').unwrap_or_default();
                let word: String = rest
                    .chars()
                    .take_while(|character| character.is_alphanumeric() || *character == '%')
                    .collect();
                // An elided word, such as the s' of a French verb, is no unit.
                let elided = rest[word.len()..].starts_with('\'');
                assert!(
                    elided || !UNITS.contains(&word.as_str()),
                    "fr {}: {{{name}}} and its unit {word} may part at a wrap",
                    entry.key
                );
            }
        }
    }
}
