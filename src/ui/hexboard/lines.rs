//! Which items the list shows and in what order: what the filter lets
//! through, what the query finds, the pinned ones first, each group under its
//! name. One word for a kind, typed alone, shows that kind.

// -- Crate Imports --
use crate::config::PanelFilter;
use crate::hexboard::{Item, Kind, Listed};
use crate::locale::{Catalog, TextKey, folded_text};
use crate::ui::copy::{
    BOARD_ALL, BOARD_FILE_WORDS, BOARD_FILES, BOARD_IMAGE_WORDS, BOARD_IMAGES, BOARD_LINK_WORDS, BOARD_LINKS, BOARD_PINNED,
    BOARD_RECENT, BOARD_TEXT,
};

/// The filters, in the order Tab goes through them.
pub(super) const FILTERS: [(PanelFilter, TextKey); 6] = [
    (PanelFilter::All, BOARD_ALL),
    (PanelFilter::Text, BOARD_TEXT),
    (PanelFilter::Links, BOARD_LINKS),
    (PanelFilter::Images, BOARD_IMAGES),
    (PanelFilter::Files, BOARD_FILES),
    (PanelFilter::Pinned, BOARD_PINNED),
];

/// One line of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line {
    Group(TextKey),
    Item(u64),
}

/// The item of a line.
pub(super) fn item_of(line: &Line) -> Option<u64> {
    match line {
        Line::Item(id) => Some(*id),
        Line::Group(_) => None,
    }
}

fn lets_through(filter: PanelFilter, item: &Item) -> bool {
    match filter {
        PanelFilter::All => true,
        PanelFilter::Text => matches!(item.kind, Kind::Text | Kind::Rich | Kind::Colour),
        PanelFilter::Links => item.kind == Kind::Link,
        PanelFilter::Images => item.kind == Kind::Image,
        PanelFilter::Files => item.kind == Kind::Files,
        PanelFilter::Pinned => item.pinned,
    }
}

/// The kind `query` is a word for, in the person's language or in English.
fn kind_asked(query: &str, catalog: &Catalog) -> Option<PanelFilter> {
    let query = folded_text(query.trim());
    let kinds = [(BOARD_IMAGE_WORDS, PanelFilter::Images), (BOARD_LINK_WORDS, PanelFilter::Links), (BOARD_FILE_WORDS, PanelFilter::Files)];
    let names = |key: TextKey| {
        let written = |catalog: &Catalog| catalog.text(key).split(',').any(|word| folded_text(word.trim()) == query);
        written(catalog) || written(Catalog::english())
    };
    kinds.into_iter().find(|(key, _)| names(*key)).map(|(_, filter)| filter)
}

/// The lines of `listed` under `query` and `filter`, less what is `out`. The groups are named
/// only when something is pinned.
pub(super) fn lines_of(listed: &Listed, query: &str, filter: PanelFilter, catalog: &Catalog, out: impl Fn(&Item) -> bool) -> Vec<Line> {
    let kind = kind_asked(query, catalog);
    let query = if kind.is_some() { "" } else { query };
    let found = listed.find(query, |item| !out(item) && lets_through(filter, item) && kind.is_none_or(|kind| lets_through(kind, item)));
    let (pinned, recent): (Vec<&Item>, Vec<&Item>) = found.into_iter().partition(|item| item.pinned);
    let group = |name: TextKey, items: &[&Item]| {
        let heading = (!pinned.is_empty() && !items.is_empty()).then_some(Line::Group(name));
        heading.into_iter().chain(items.iter().map(|item| Line::Item(item.id))).collect::<Vec<Line>>()
    };
    [group(BOARD_PINNED, &pinned), group(BOARD_RECENT, &recent)].concat()
}

/// The item chosen as the list is made: with nothing typed the newest that is
/// not pinned, else the first found.
pub(super) fn first_choice(lines: &[Line], nothing_typed: bool) -> Option<u64> {
    let recent = lines.iter().position(|line| *line == Line::Group(BOARD_RECENT)).filter(|_| nothing_typed);
    lines[recent.unwrap_or(0)..].iter().find_map(item_of)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Line, first_choice, lines_of};
    use crate::config::PanelFilter;
    use crate::locale::Catalog;
    use crate::ui::copy::{BOARD_PINNED, BOARD_RECENT};
    use crate::ui::hexboard::board_harness::{COLOUR, FILE, FILES, IMAGE, LINK, MISSING, RICH, SIGNATURE, TEXT, sample_list};

    fn ids(query: &str, filter: PanelFilter) -> Vec<u64> {
        lines_of(&sample_list(), query, filter, Catalog::bundled("fr").expect("bundled"), |_| false).iter().filter_map(super::item_of).collect()
    }

    #[test]
    fn the_pinned_come_first_under_their_name_and_the_newest_other_is_chosen() {
        let lines = lines_of(&sample_list(), "", PanelFilter::All, Catalog::english(), |_| false);
        assert_eq!(lines[0], Line::Group(BOARD_PINNED));
        assert_eq!((lines[1], lines[2], lines[3]), (Line::Item(SIGNATURE), Line::Group(BOARD_RECENT), Line::Item(TEXT)));
        assert_eq!(first_choice(&lines, true), Some(TEXT));
        assert_eq!(first_choice(&lines, false), Some(SIGNATURE), "a search chooses its first match");
        let files = lines_of(&sample_list(), "", PanelFilter::Files, Catalog::english(), |_| false);
        assert_eq!(files[0], Line::Item(FILE), "no name over the only group");
        assert_eq!(first_choice(&files, true), Some(FILE));
        assert_eq!(first_choice(&[], true), None);
    }

    #[test]
    fn a_filter_and_a_query_hold_together_and_a_word_for_a_kind_shows_it() {
        assert_eq!(ids("", PanelFilter::Text), [SIGNATURE, TEXT, COLOUR, RICH]);
        assert_eq!(ids("", PanelFilter::Pinned), [SIGNATURE]);
        assert_eq!(ids("ridge", PanelFilter::All), [FILES]);
        assert_eq!(ids("ridge", PanelFilter::Text), [0; 0]);
        for word in ["image", "Images "] {
            assert_eq!(ids(word, PanelFilter::All), [IMAGE], "{word}");
        }
        assert_eq!(ids("liens", PanelFilter::All), [LINK]);
        assert_eq!(ids("link", PanelFilter::All), [LINK], "the English word too");
        assert_eq!(ids("fichier", PanelFilter::All), [FILE, FILES, MISSING]);
        assert_eq!(ids("fichier", PanelFilter::Links), [0; 0], "typing never changes the filter");
    }
}
