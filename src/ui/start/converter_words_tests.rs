//! Which words put the converter first (its own, in every language, and never
//! another action's), and where the "Convert ..." row stands against names
//! that start the query.

// -- Crate Imports --
use super::catalog::{EntryRun, ResultLine, find};
use super::converter_entry_tests::{is_converter, is_prefilled_row, press, start_with, typed};
use super::start_copy::{HEADER_ACTIONS, HEADER_APPS};
use super::{StartKey, StartModifiers, StartRun};
use crate::locale::{Catalog, folded_text, offered_languages};
use crate::ui::copy::{QUICK_ACTIONS, converter_first_words, found_by_words};
use crate::ui::widget::QuickAction;

#[test]
fn a_word_another_action_owns_ranks_the_converter_as_any_action() {
    for (query, tag) in [("measure", "en"), ("mesure", "fr"), ("couleur", "fr")] {
        let lines = find(query, &start_with(tag, &[]).searched());
        let headers = lines.iter().filter(|line| **line == ResultLine::Header(HEADER_ACTIONS)).count();
        assert_eq!(headers, 1, "{query}: one Actions header");
        assert!(lines.iter().any(is_converter), "{query}: still found");
        assert!(!is_converter(&lines[1]), "{query}: not first");
    }
    let mut start = start_with("en", &[]);
    typed(&mut start, "measure");
    let run = press(&mut start, StartKey::Enter, StartModifiers::default());
    assert_eq!(run, Some(StartRun::Quick(QuickAction::Measure)));
}

#[test]
fn no_word_that_puts_the_converter_first_belongs_to_another_action() {
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for copy in QUICK_ACTIONS.iter().filter(|copy| copy.action != QuickAction::Converter) {
            let owned = folded_text(&format!("{} {}", catalog.text(copy.name), found_by_words(copy, catalog)));
            for word in converter_first_words(catalog) {
                assert!(!owned.contains(&folded_text(&word)), "{tag}: {word:?} also belongs to {:?}", copy.action);
            }
        }
    }
}

#[test]
fn the_converter_is_found_in_either_language_from_either_ui() {
    for (tag, queries) in [
        ("en", ["convertisseur", "UNITES", "conversion d'unites", "converter"]),
        ("fr", ["converter", "UNITS", "colour converter", "convertisseur"]),
    ] {
        let start = start_with(tag, &["Convertisseur PDF"]);
        for query in queries {
            let lines = find(query, &start.searched());
            assert_eq!(lines[0], ResultLine::Header(HEADER_ACTIONS), "{tag} {query}");
            assert!(is_converter(&lines[1]), "{tag} {query}");
        }
    }
}

#[test]
fn a_huge_or_overlong_value_offers_nothing() {
    let start = start_with("en", &[]);
    for query in [format!("{} km", "9".repeat(400)), format!("1{}km", " ".repeat(130))] {
        let lines = find(&query, &start.searched());
        assert!(!lines.iter().any(is_prefilled_row), "{}", query.len());
        assert!(!lines.iter().any(|line| matches!(line, ResultLine::Entry(entry) if entry.title.contains("inf"))));
    }
    // The cap and the finite check each refuse on their own.
    assert!(super::answers::bare_value(&format!("{} km", "9".repeat(400)), Catalog::english()).is_none());
    assert!(super::answers::bare_value(&format!("1{}km", " ".repeat(130)), Catalog::english()).is_none());
    assert!(super::answers::bare_value("1 km", Catalog::english()).is_some());
}

#[test]
fn a_name_that_starts_the_query_keeps_the_first_place_over_the_convert_row() {
    let start = start_with("en", &["4K Video Downloader"]);
    let lines = find("4k", &start.searched());
    assert_eq!(lines[0], ResultLine::Header(HEADER_APPS), "the app first");
    let row = lines.iter().position(is_prefilled_row).expect("the row is still offered");
    assert!(row > 1);
    let mut typed_start = start_with("en", &["4K Video Downloader"]);
    typed(&mut typed_start, "4k");
    let selected = typed_start.selected.expect("selected");
    assert!(matches!(&typed_start.lines[selected], ResultLine::Entry(entry) if matches!(entry.run, EntryRun::Open(..))));
    let first = find("10 km", &start_with("en", &["Maps"]).searched());
    assert!(is_prefilled_row(&first[1]), "no name starts it: the row stays first");
}
