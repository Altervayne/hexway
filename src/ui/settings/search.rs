//! Finding a setting by what a person calls it: the query matches a row's
//! label, its help line or its words, Windows' own among them ("taskbar
//! position", "auto-hide", "combine taskbar buttons"). Every word of the query
//! has to be found; the run of the label the whole query matches is bold.
//! Results keep the page order, each row once.

// -- Crate Imports --
use super::pages::Page;
use super::rows::{RowSpec, page_rows};

/// One row a query found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) struct SearchHit {
    pub(in crate::ui) spec: RowSpec,
    pub(in crate::ui) page: Page,
    /// The run of the label the query matches, in bytes.
    pub(in crate::ui) matched: Option<(usize, usize)>,
}

/// The rows `query` finds, by page. A blank query finds nothing.
pub(in crate::ui) fn search_rows(query: &str) -> Vec<SearchHit> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let words: Vec<&str> = needle.split_whitespace().collect();
    let mut hits: Vec<SearchHit> = Vec::new();
    for page in Page::ALL {
        for spec in page_rows(page) {
            if hits.iter().any(|hit| hit.spec.id == spec.id) || !finds(spec, &words) {
                continue;
            }
            hits.push(SearchHit {
                spec: *spec,
                page,
                matched: matched_run(spec.label, &needle),
            });
        }
    }
    hits
}

/// Whether every word is somewhere in the row's text.
fn finds(spec: &RowSpec, words: &[&str]) -> bool {
    let haystack = format!(
        "{} {} {} {}",
        spec.label, spec.help, spec.keywords, spec.group
    )
    .to_lowercase();
    // A hyphen or a space between words matches either: "auto-hide" and
    // "autohide" both find what says auto-hide.
    let squeezed: String = haystack
        .chars()
        .filter(|character| *character != '-')
        .collect();
    words.iter().all(|word| {
        let word_squeezed: String = word.chars().filter(|character| *character != '-').collect();
        haystack.contains(word) || squeezed.contains(&word_squeezed)
    })
}

/// Where `needle` (lower case) sits in `label`, in bytes.
fn matched_run(label: &str, needle: &str) -> Option<(usize, usize)> {
    let lower = label.to_lowercase();
    // Lower-casing keeps byte lengths for the ASCII labels rows carry.
    if lower.len() != label.len() {
        return None;
    }
    let start = lower.find(needle)?;
    Some((start, start + needle.len()))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::search_rows;
    use crate::ui::settings::rows::RowId;

    fn found(query: &str) -> Vec<RowId> {
        search_rows(query).iter().map(|hit| hit.spec.id).collect()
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
        let hits = search_rows("open start");
        let opens = hits
            .iter()
            .filter(|hit| hit.spec.id == RowId::StartHotkey)
            .count();
        assert!(opens <= 1);
        let accent = search_rows("Accent");
        assert_eq!(accent[0].matched, Some((0, 6)));
        assert!(search_rows("   ").is_empty());
        assert!(search_rows("wallpaper").is_empty());
    }
}
