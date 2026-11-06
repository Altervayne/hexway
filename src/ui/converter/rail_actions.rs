//! What the rail does to the window: a kind chosen by a click or an arrow, the
//! search text edited, its highlight stepped, a hit taken. The kind or unit
//! chosen is shown at once, and the rail brings its row into view. Moving
//! from kind to kind with the keys ends a search, since the list it left
//! behind no longer shows where the page is.

// -- Crate Imports --
use super::rail_rows::{RailRow, listed_places};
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
        let left_tool = self.tools.leave();
        self.model.select_category(category, catalog) || left_tool
    }

    /// Show the page of the rail's row `place`. Reports whether the page
    /// changed.
    fn select_place(&mut self, place: RailRow, catalog: &Catalog) -> bool {
        match place {
            RailRow::Category(category) => self.select_category(category, catalog),
            RailRow::Tool(tool) => self.select_tool(tool),
            RailRow::Header(_) => false,
        }
    }

    /// Step the page shown by `step` places down the rail, stopping at its
    /// ends. Reports whether anything changed.
    pub(in crate::ui) fn step_category(&mut self, step: isize, catalog: &Catalog) -> bool {
        let ended = self.clear_search();
        let places = listed_places();
        let Some(at) = places.iter().position(|place| *place == self.place()) else {
            return ended;
        };
        let next = at.saturating_add_signed(step).min(places.len() - 1);
        self.select_place(places[next], catalog) || ended
    }

    /// Show the rail's first page, or its last. Reports whether anything
    /// changed.
    pub(in crate::ui) fn go_to_end_category(&mut self, last: bool, catalog: &Catalog) -> bool {
        let ended = self.clear_search();
        let places = listed_places();
        let end = if last { places.last() } else { places.first() };
        end.is_some_and(|place| self.select_place(*place, catalog)) || ended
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
            Hit::Category(category) => self.select_category(category, catalog),
            Hit::Tool(tool) => self.select_tool(tool),
            Hit::Unit(unit) => {
                let left_tool = self.tools.leave();
                self.model.select_unit(unit, catalog) || left_tool
            }
        }
    }
}
