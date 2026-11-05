//! What the rail does to the window: a kind chosen by a click or an arrow, the
//! search text edited, its highlight stepped, a hit taken. The kind or unit
//! chosen is shown at once, and the rail brings its row into view. Moving
//! from kind to kind with the keys ends a search, since the list it left
//! behind no longer shows where the page is.

// -- Crate Imports --
use super::rail_rows::listed_categories;
use super::rail_search::Hit;
use super::window::ConverterState;
use crate::locale::Catalog;
use crate::ui::controls::TextEdit;
use crate::ui::start::converter_core::CategoryRef;

impl ConverterState {
    /// Show `category`. Reports whether the page changed.
    pub(in crate::ui) fn select_category(&mut self, category: CategoryRef, catalog: &Catalog) -> bool {
        self.rail.reveal();
        self.picker = None;
        self.model.select_category(category, catalog)
    }

    /// Step the kind shown by `step` places down the rail, stopping at its
    /// ends. Reports whether anything changed.
    pub(in crate::ui) fn step_category(&mut self, step: isize, catalog: &Catalog) -> bool {
        let ended = self.clear_search();
        let kinds = listed_categories();
        let Some(at) = kinds.iter().position(|kind| *kind == self.model.category()) else {
            return ended;
        };
        let next = at.saturating_add_signed(step).min(kinds.len() - 1);
        self.select_category(kinds[next], catalog) || ended
    }

    /// Show the rail's first kind, or its last. Reports whether anything
    /// changed.
    pub(in crate::ui) fn go_to_end_category(&mut self, last: bool, catalog: &Catalog) -> bool {
        let ended = self.clear_search();
        let kinds = listed_categories();
        let end = if last { kinds.last() } else { kinds.first() };
        end.is_some_and(|kind| self.select_category(*kind, catalog)) || ended
    }

    /// Edit the search text with `apply`. A change of text finds again and
    /// the page follows the first hit. Reports whether anything changed.
    pub(in crate::ui) fn edit_search(&mut self, catalog: &Catalog, apply: impl FnOnce(&mut TextEdit) -> bool) -> bool {
        let before = self.rail.search.field().text().to_owned();
        let changed = self.rail.search.edit(catalog, apply);
        if self.rail.search.field().text() != before {
            self.rail.scroll_to_top();
            if let Some(hit) = self.rail.search.following() {
                self.apply_hit(hit, catalog);
            }
        }
        changed
    }

    /// Move the highlight by `step` hits, the page following. Reports whether
    /// it moved.
    pub(in crate::ui) fn step_hit(&mut self, step: isize, catalog: &Catalog) -> bool {
        let moved = self.rail.search.step(step);
        if let Some(hit) = self.rail.search.chosen().filter(|_| moved) {
            self.apply_hit(hit, catalog);
        }
        moved
    }

    /// Take the highlighted hit and end the search. Reports whether anything
    /// changed.
    pub(in crate::ui) fn commit_search(&mut self, catalog: &Catalog) -> bool {
        let applied = self.rail.search.chosen().is_some_and(|hit| self.apply_hit(hit, catalog));
        self.clear_search() || applied
    }

    /// Take hit `at` and end the search. Reports whether anything changed.
    pub(in crate::ui) fn commit_hit(&mut self, at: usize, catalog: &Catalog) -> bool {
        self.rail.search.choose(at);
        self.commit_search(catalog)
    }

    /// Empty the search, the list going back to the kinds with the one shown
    /// in view. Reports whether there was text.
    pub(in crate::ui) fn clear_search(&mut self) -> bool {
        let had = self.rail.search.clear();
        if had {
            self.rail.reveal();
        }
        had
    }

    fn apply_hit(&mut self, hit: Hit, catalog: &Catalog) -> bool {
        self.rail.reveal();
        self.picker = None;
        match hit {
            Hit::Category(category) => self.model.select_category(category, catalog),
            Hit::Unit(unit) => self.model.select_unit(unit, catalog),
        }
    }
}
