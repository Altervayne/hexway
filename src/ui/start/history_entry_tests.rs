//! Start's History action: found by its name and its keywords in both
//! languages, listed once among the actions, and kept apart from the colour
//! history's.

// -- Crate Imports --
use super::catalog::{EntryRun, ResultLine, find};
use super::converter_entry_tests::start_with;
use super::{Start, StartActionEntry};
use crate::locale::Catalog;
use crate::ui::copy::{QUICK_ACTIONS, found_by_words};
use crate::ui::widget::QuickAction;

/// Start in the language `tag` offering the History and Colour history actions.
fn start_offering_history(tag: &str) -> Start {
    let mut start = start_with(tag, &[]);
    let catalog = Catalog::bundled(tag).expect("bundled");
    // In the table's order, as the application offers them.
    for copy in QUICK_ACTIONS.iter().filter(|copy| matches!(copy.action, QuickAction::ModuleHistory | QuickAction::ColourHistory)) {
        let action = copy.action;
        start.actions.push(StartActionEntry {
            label: catalog.text(copy.name).to_owned(),
            action,
            confirm: None,
            keywords: found_by_words(copy, catalog),
            note: None,
        });
    }
    start
}

fn listed(lines: &[ResultLine], action: QuickAction) -> usize {
    let is = |line: &&ResultLine| matches!(line, ResultLine::Entry(entry) if entry.run == EntryRun::Quick(action, None));
    lines.iter().filter(is).count()
}

#[test]
fn the_history_action_is_found_by_its_english_name_and_keywords() {
    let start = start_offering_history("en");
    for query in ["history", "recent", "screenshots", "recordings", "hexspan"] {
        let lines = find(query, &start.searched());
        assert_eq!(listed(&lines, QuickAction::ModuleHistory), 1, "{query}");
    }
    let lines = find("palette", &start.searched());
    assert_eq!(listed(&lines, QuickAction::ModuleHistory), 0, "a colour word finds the colour history only");
    assert_eq!(listed(&lines, QuickAction::ColourHistory), 1);
}

fn place(lines: &[ResultLine], action: QuickAction) -> usize {
    let is = |line: &ResultLine| matches!(line, ResultLine::Entry(entry) if entry.run == EntryRun::Quick(action, None));
    lines.iter().position(is).expect("listed")
}

#[test]
fn the_typed_word_history_ranks_the_history_before_the_colour_history_in_both_languages() {
    for (tag, query) in [("en", "history"), ("fr", "historique")] {
        let start = start_offering_history(tag);
        let lines = find(query, &start.searched());
        assert!(place(&lines, QuickAction::ModuleHistory) < place(&lines, QuickAction::ColourHistory), "{tag} {query}");
    }
}

#[test]
fn the_history_action_is_found_by_its_french_name_and_keywords_folded() {
    let start = start_offering_history("fr");
    for query in ["historique", "r\u{e9}cent", "recent", "captures", "enregistrements", "ecran"] {
        let lines = find(query, &start.searched());
        assert_eq!(listed(&lines, QuickAction::ModuleHistory), 1, "{query}");
    }
}
