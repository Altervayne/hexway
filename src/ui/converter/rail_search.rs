//! The rail's search: the text typed and the hits it finds, listed as the
//! kinds and then the units. Names are matched folded, in every bundled
//! language, so "reaumur" finds the degree Reaumur and "energie" finds Energy
//! whichever language shows. The hit highlighted at first is the best match
//! of either list: a name that starts with the text before one that holds it,
//! a whole name before part of one, the active language before another, a
//! kind before a unit on a tie. The page follows it as the text changes from
//! the second character on, so the first letter of a word never moves it.

// -- Crate Imports --
use super::rail_rows::{RailRow, Tool, listed_places, short_name};
use crate::locale::{Catalog, TextKey, folded_needle};
use crate::ui::controls::TextEdit;
use crate::ui::start::converter_core::{
    CategoryRef, Closeness, UnitRef, closeness, search_languages, unit_matches,
};

/// How many characters the text needs before the page follows a hit.
const MINIMUM_JUMP: usize = 2;
/// The most hits the rail lists.
const MAXIMUM_HITS: usize = 40;

/// One thing the search found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Hit {
    Category(CategoryRef),
    /// A page of the Tools group.
    Tool(Tool),
    Unit(UnitRef),
}

/// The search text, what it found and which hit is highlighted.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui) struct Search {
    edit: TextEdit,
    hits: Vec<Hit>,
    highlighted: usize,
}

impl Search {
    pub(in crate::ui) fn field(&self) -> &TextEdit {
        &self.edit
    }

    /// Whether there is text to search for.
    pub(in crate::ui) fn is_active(&self) -> bool {
        !self.edit.text().trim().is_empty()
    }

    pub(super) fn hits(&self) -> &[Hit] {
        &self.hits
    }

    pub(super) fn highlighted(&self) -> usize {
        self.highlighted
    }

    /// Edit the text with `apply`; when it changes the hits are found again
    /// and the best match is highlighted. Reports whether anything changed.
    pub(in crate::ui) fn edit(&mut self, catalog: &Catalog, apply: impl FnOnce(&mut TextEdit) -> bool) -> bool {
        let before = self.edit.text().to_owned();
        let changed = apply(&mut self.edit);
        if self.edit.text() != before {
            (self.hits, self.highlighted) = find(self.edit.text(), catalog);
        }
        changed
    }

    /// Empty the text. Reports whether there was any.
    pub(in crate::ui) fn clear(&mut self) -> bool {
        let had = !self.edit.is_empty();
        *self = Search::default();
        had
    }

    /// Move the highlight by `step` hits, stopping at the ends. Reports
    /// whether it moved.
    pub(in crate::ui) fn step(&mut self, step: isize) -> bool {
        let last = self.hits.len().saturating_sub(1);
        let next = self.highlighted.saturating_add_signed(step).min(last);
        let moved = next != self.highlighted;
        self.highlighted = next;
        moved
    }

    /// The highlighted hit, for Enter.
    pub(in crate::ui) fn chosen(&self) -> Option<Hit> {
        self.hits.get(self.highlighted).copied()
    }

    /// The highlighted hit when the page follows it as the text changes:
    /// from the second character on.
    pub(in crate::ui) fn following(&self) -> Option<Hit> {
        self.chosen().filter(|_| self.edit.text().trim().chars().count() >= MINIMUM_JUMP)
    }

    /// Highlight hit `at`, when there is one.
    pub(in crate::ui) fn choose(&mut self, at: usize) {
        if at < self.hits.len() {
            self.highlighted = at;
        }
    }
}

/// What `query` finds, the kinds and Tools pages then the units, each best
/// match first and then in the rail's or the table's order, and the place of
/// the best match of both lists.
fn find(query: &str, catalog: &Catalog) -> (Vec<Hit>, usize) {
    let needle = folded_needle(query);
    if needle.is_empty() {
        return (Vec::new(), 0);
    }
    let languages = search_languages(catalog);
    let closeness_of = |keys: [Option<TextKey>; 2]| {
        let names: Vec<(usize, &str)> = keys
            .into_iter()
            .flatten()
            .flat_map(|key| languages.iter().enumerate().map(move |(place, language)| (place, language.text(key))))
            .collect();
        closeness(names, &needle)
    };
    let mut kinds: Vec<(Closeness, usize, Hit)> = listed_places()
        .into_iter()
        .enumerate()
        .filter_map(|(place, row)| {
            let (hit, keys) = match row {
                RailRow::Category(category) => (Hit::Category(category), [Some(category.name()), short_name(category)]),
                RailRow::Tool(tool) => (Hit::Tool(tool), [Some(tool.name()), Some(tool.aliases())]),
                RailRow::Header(_) => return None,
            };
            Some((closeness_of(keys)?, place, hit))
        })
        .collect();
    kinds.sort_unstable_by_key(|(found, place, _)| (*found, *place));
    let units = unit_matches(query, catalog);
    // A kind wins a tie with a unit.
    let best_is_unit = match (kinds.first(), units.first()) {
        (Some((kind, ..)), Some((unit, _))) => unit < kind,
        (None, Some(_)) => true,
        _ => false,
    };
    let best = if best_is_unit { kinds.len() } else { 0 };
    let kinds = kinds.into_iter().map(|(.., hit)| hit);
    let hits = kinds.chain(units.into_iter().map(|(_, unit)| Hit::Unit(unit))).take(MAXIMUM_HITS).collect();
    (hits, best)
}
