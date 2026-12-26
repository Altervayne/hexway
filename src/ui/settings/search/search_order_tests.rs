//! The order a search shows its rows in, on the rows themselves: a name's
//! match before any other's, a word or its start before the middle of one,
//! and the page order where two are alike.

// -- Crate Imports --
use super::{Found, Words, finds, search_rows};
use crate::locale::Catalog;
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;

fn found(query: &str, tag: &str) -> Vec<RowId> {
    let catalog = Catalog::bundled(tag).expect("bundled");
    search_rows(query, catalog).into_iter().map(|hit| hit.spec.id).collect()
}

#[test]
fn a_row_s_name_comes_before_another_s_description() {
    for (query, tag, first, later) in [
        ("quit", "en", RowId::Quit, RowId::BluetoothGuard),
        ("quitter", "fr", RowId::Quit, RowId::BluetoothGuard),
        ("mode", "en", RowId::Mode, RowId::Preset),
        ("mode", "fr", RowId::Mode, RowId::Preset),
        ("MODE", "en", RowId::Mode, RowId::Preset),
    ] {
        let rows = found(query, tag);
        assert_eq!(rows.first(), Some(&first), "{query} {tag}: {rows:?}");
        assert!(!rows.contains(&later) || rows.iter().position(|row| *row == later) > Some(0), "{query} {tag}");
    }
    assert!(found("mode", "en").contains(&RowId::Preset), "still found, further down");
    assert!(found("quit", "en").contains(&RowId::BluetoothGuard), "still found, further down");
}

#[test]
fn accents_and_case_change_no_order() {
    for (plain, accented) in [("epaisseur", "\u{c9}paisseur"), ("ecran", "\u{e9}cran"), ("reglage", "R\u{e9}glage")] {
        assert_eq!(found(plain, "fr"), found(accented, "fr"), "{plain}");
    }
    assert_eq!(found("epaisseur", "fr").first(), Some(&RowId::Thickness));
}

/// Every query's rows climb no rank, and rows of one rank keep the pages'
/// order.
#[test]
fn the_ranks_only_go_down_and_equal_rows_keep_the_page_order() {
    let page_at = |page: Page| Page::ALL.iter().position(|kept| *kept == page).expect("a page");
    for (tag, queries) in [
        ("en", ["quit", "mode", "start", "bar", "screen", "hide", "ring", "quiet mode", "de"]),
        ("fr", ["quitter", "mode", "demarrer", "barre", "ecran", "masque", "anneau", "mode calme", "de"]),
    ] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for query in queries {
            let words: Vec<&str> = query.split_whitespace().collect();
            let hits = search_rows(query, catalog);
            assert!(!hits.is_empty(), "{tag} {query}");
            let places: Vec<(Found, usize)> =
                hits.iter().map(|hit| (finds(&hit.spec, &words, catalog).expect("found"), page_at(hit.page))).collect();
            assert!(places.is_sorted(), "{tag} {query}: {places:?}");
        }
    }
}

#[test]
fn a_word_s_start_is_told_from_its_middle_and_a_hyphen_or_an_apostrophe_starts_one() {
    let words = Words::of("Auto-hide the taskbar, l'\u{c9}cran");
    for (word, starts) in [
        ("auto", Some(true)),
        ("hide", Some(true)),
        ("autohide", Some(true)),
        ("auto-hide", Some(true)),
        ("bar", Some(false)),
        ("ecran", Some(true)),
        ("lecran", Some(true)),
        ("cran", Some(false)),
        ("dock", None),
    ] {
        assert_eq!(words.starts(word), starts, "{word}");
    }
}

#[test]
fn a_row_ranks_by_its_word_furthest_from_the_name() {
    let english = Catalog::english();
    let spec = search_rows("quit", english).into_iter().find(|hit| hit.spec.id == RowId::Quit).expect("found").spec;
    assert_eq!(finds(&spec, &["quit", "hexway"], english), Some(Found::LabelWord));
    assert_eq!(finds(&spec, &["uit"], english), Some(Found::LabelMiddle));
    assert_eq!(finds(&spec, &["quit", "menu"], english), Some(Found::Word), "the menu is in its other words");
    assert_eq!(finds(&spec, &["quit", "wallpaper"], english), None);
}
