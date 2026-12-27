//! Finding a setting by what a person calls it: the query matches a row's
//! label, its help line, its group, the sheets it opens or sits under, or its
//! words, Windows' own among them ("taskbar position", "auto-hide", "combine
//! taskbar buttons"), in the active language, plus the English words, so
//! "taskbar" still finds a row in any language. Case, accents and ligatures
//! fold away. Every word of the query has to be found; the run of the label
//! the whole query matches is bold. A row found by its label comes before one
//! found by its other words, and within each a word or its start before the
//! middle of one; equal rows keep the page order. Each row shows once, on its
//! home page. Every row is found whatever the state; one revealed in place
//! leads to what reveals it.

// Submodules.
#[cfg(test)]
mod board_corpus_tests;
#[cfg(test)]
mod search_corpus_tests;
#[cfg(test)]
mod search_order_tests;

// -- Crate Imports --
use super::SettingsView;
use super::page_words::{row_help, row_label};
use super::row_rule::{revealer, row_shown};
use super::pages::Page;
use super::rows::{RowId, RowSpec, home_of, page_rows};
use super::sheet::row_sheet_words;
use crate::locale::{Catalog, folded_needle, folded_text, locate};

/// One row a query found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) struct SearchHit {
    pub(in crate::ui) spec: RowSpec,
    pub(in crate::ui) page: Page,
    /// The run of the label the query matches, in bytes of the label in the
    /// language it was found in.
    pub(in crate::ui) matched: Option<(usize, usize)>,
}

/// Where a query's word is found, the best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Found {
    /// The label has it, whole or as a word's start.
    LabelWord,
    /// The label has it inside a word.
    LabelMiddle,
    /// The row's other words have it, whole or as a word's start.
    Word,
    Middle,
}

/// The rows `query` finds in `catalog`'s words, the best match first, then by
/// page. A blank query finds nothing.
pub(in crate::ui) fn search_rows(query: &str, catalog: &Catalog) -> Vec<SearchHit> {
    let needle = folded_needle(query);
    if needle.is_empty() {
        return Vec::new();
    }
    let folded_query: String = needle.iter().collect();
    let words: Vec<&str> = folded_query.split_whitespace().collect();
    let mut hits: Vec<(Found, SearchHit)> = Vec::new();
    for page in Page::ALL.into_iter().filter(|page| *page != Page::GetStarted) {
        for spec in page_rows(page) {
            if hits.iter().any(|(_, hit)| hit.spec.id == spec.id)
                || !searched(spec.id)
                || home_of(spec.id).is_some_and(|home| home != page)
            {
                continue;
            }
            let Some(found) = finds(spec, &words, catalog) else {
                continue;
            };
            let matched = row_label(spec, catalog)
                .and_then(|label| locate(&label, &needle))
                .map(|(start, end, _)| (start, end));
            hits.push((found, SearchHit { spec: *spec, page, matched }));
        }
    }
    hits.sort_by_key(|(found, _)| *found);
    hits.into_iter().map(|(_, hit)| hit).collect()
}

impl SettingsView {
    /// The rows `query` finds that lead somewhere now: each shown where it
    /// lives, or revealed in place by a row that is. A row with nothing to
    /// choose between, or one only a preview holds, is left out while it is
    /// absent. A row of a module not added leads to the module's card.
    pub(in crate::ui) fn find(&self, query: &str) -> Vec<SearchHit> {
        let screen = self.selected_screen();
        let lands = |hit: &SearchHit| {
            let row = revealer(&self.model, screen, hit.spec.id).map_or(hit.spec.id, |by| by.row);
            row_shown(&self.model, hit.page, screen, row)
        };
        search_rows(query, self.catalog).into_iter().filter(lands).collect()
    }
}

/// Whether search offers row `id`: not "What changes", whose words the
/// switch's sheet carries, nor an empty list's line, nor the width that the
/// thickness row already stands for.
pub(super) fn searched(id: RowId) -> bool {
    !matches!(id, RowId::TaskbarChanges | RowId::HiveHotkeysEmpty | RowId::ScreenWidth)
}

/// Where the row has every (folded) word, as the one found the furthest from
/// its label says; `None` when one is nowhere.
fn finds(spec: &RowSpec, words: &[&str], catalog: &Catalog) -> Option<Found> {
    let label = Words::of(&row_label(spec, catalog).unwrap_or_default());
    let others = Words::of(&format!(
        "{} {} {} {} {}",
        row_help(spec, catalog).unwrap_or_default(),
        catalog.text(spec.keywords),
        catalog.text(spec.group),
        row_sheet_words(spec, catalog),
        Catalog::english().text(spec.keywords),
    ));
    let place = |word: &&str| match (label.starts(word), others.starts(word)) {
        (Some(true), _) => Some(Found::LabelWord),
        (Some(false), _) => Some(Found::LabelMiddle),
        (None, Some(true)) => Some(Found::Word),
        (None, Some(false)) => Some(Found::Middle),
        (None, None) => None,
    };
    words.iter().map(place).try_fold(Found::LabelWord, |furthest, found| Some(furthest.max(found?)))
}

/// Folded text, and the same with its hyphens and apostrophes out: "auto-hide"
/// and "autohide" both find what says auto-hide, "lecran" finds "l'ecran".
struct Words {
    folded: String,
    squeezed: String,
}

impl Words {
    fn of(text: &str) -> Words {
        let folded = folded_text(text);
        Words { squeezed: squeezed(&folded), folded }
    }

    /// Whether a word of the text starts with `word`, or only holds it
    /// further in; `None` when none does.
    fn starts(&self, word: &str) -> Option<bool> {
        let squeezed_word = squeezed(word);
        let mut held = false;
        for (text, word) in [(self.folded.as_str(), word), (&self.squeezed, &squeezed_word)] {
            for (at, _) in text.match_indices(word) {
                held = true;
                if !text[..at].ends_with(char::is_alphanumeric) {
                    return Some(true);
                }
            }
        }
        held.then_some(false)
    }
}

fn squeezed(text: &str) -> String {
    text.chars().filter(|character| !matches!(character, '-' | '\'')).collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::search_rows;
    use crate::locale::Catalog;
    use crate::ui::settings::rows::RowId;

    fn found(query: &str) -> Vec<RowId> {
        search_rows(query, Catalog::english())
            .iter()
            .map(|hit| hit.spec.id)
            .collect()
    }

    #[test]
    fn windows_words_find_hexways_rows() {
        assert!(found("combine taskbar buttons").contains(&RowId::Grouping));
        assert!(found("small taskbar").contains(&RowId::Thickness));
        assert!(found("shortcut").contains(&RowId::StartHotkey));
        assert!(found("shortcut").contains(&RowId::PutBackHotkey));
        assert!(found("quit").contains(&RowId::Quit));
        assert!(found("exit").contains(&RowId::Quit));
    }

    #[test]
    fn a_row_is_found_once_and_its_label_match_is_marked() {
        let english = Catalog::english();
        let hits = search_rows("open start", english);
        let opens = hits
            .iter()
            .filter(|hit| hit.spec.id == RowId::StartHotkey)
            .count();
        assert!(opens <= 1);
        let accent = search_rows("Accent", english);
        let row = accent.iter().find(|hit| hit.spec.id == RowId::Accent).expect("the accent row");
        assert_eq!(row.matched, Some((0, 6)));
        assert!(search_rows("   ", english).is_empty());
        assert!(search_rows("wallpaper", english).is_empty());
    }

    #[test]
    fn every_row_is_found_whatever_its_state_once_on_its_home_page() {
        use crate::ui::settings::pages::Page;
        let english = Catalog::english();
        let page_of = |query: &str, row: RowId| {
            let hits = search_rows(query, english);
            assert_eq!(hits.iter().filter(|hit| hit.spec.id == row).count(), 1, "{query}: {row:?} once");
            hits.into_iter().find(|hit| hit.spec.id == row).map(|hit| hit.page)
        };
        assert_eq!(page_of("windows key opens", RowId::WinKeyStart), Some(Page::Taskbar));
        assert_eq!(page_of("leave the windows key", RowId::LeaveWinKeyTo), Some(Page::Taskbar));
        assert_eq!(page_of("quiet mode shortcut", RowId::QuietHotkey), Some(Page::QuickSettings));
        assert_eq!(page_of("put windows back", RowId::PutBackHotkey), Some(Page::Hives));
        assert_eq!(page_of("reveal delay", RowId::RevealDelay), Some(Page::Screens), "revealed in place, still found");
        assert_eq!(page_of("logo shows status", RowId::LivingMark), Some(Page::Appearance), "moved with its row");
        assert_eq!(page_of("remove unused pictures", RowId::RemoveUnusedPictures), Some(Page::Setup));
        assert_eq!(page_of("tray", RowId::TrayPage), Some(Page::Bar), "a door, by its page's own name");
    }

    #[test]
    fn french_finds_by_its_own_words_without_accents_and_by_english_keywords() {
        let french = Catalog::bundled("fr").expect("bundled");
        let in_french = |query: &str| -> Vec<RowId> {
            search_rows(query, french)
                .iter()
                .map(|hit| hit.spec.id)
                .collect()
        };
        assert!(in_french("epaisseur").contains(&RowId::Thickness));
        assert!(in_french("taskbar").contains(&RowId::Grouping));
        assert!(in_french("raccourci").contains(&RowId::StartHotkey));
        let hits = search_rows("epaisseur", french);
        let thickness = hits
            .iter()
            .find(|hit| hit.spec.id == RowId::Thickness)
            .expect("found");
        assert_eq!(thickness.matched, Some((0, "\u{c9}paisseur".len())));
    }
}
