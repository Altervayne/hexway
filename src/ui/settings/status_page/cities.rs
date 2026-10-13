//! The world clock cities beside the field that adds a place: every city of
//! the places' catalog as a button, in the order of their names in the
//! language shown, three to a row. What the field holds narrows them to the
//! cities it names in any language Hexway speaks, accents and case ignored,
//! packed from
//! the first; the grid keeps its size, so nothing below it moves while the
//! person types. A click adds the city as the field would; a city already a
//! world clock, or any city while both clocks are set, stays shown and
//! answers nothing.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::copy;
use super::super::outcome::SettingsOutcome;
use super::super::row_controls::RowButton;
use super::super::rows::RowId;
use super::draw::line_target;
use crate::locale::{Catalog, folded_text, offered_languages};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::ButtonKind;
use crate::ui::copy::{PLACES, place_name, world_clock_name};

/// The cities across a row, a row's height with the gap under it, and the
/// gap between two cities.
const ACROSS: usize = 3;
const ROW: f32 = 32.0;
const GAP: f32 = 8.0;
const BUTTON: f32 = 24.0;

/// The grid's height: every city's row, whatever the field narrows it to.
pub(super) fn cities_height() -> f32 {
    PLACES.len().div_ceil(ACROSS) as f32 * ROW
}

/// Each city's place in `PLACES`, in the order of its name in `catalog`'s
/// language, accents and case ignored.
pub(super) fn cities_in_order(catalog: &Catalog) -> Vec<usize> {
    let mut order: Vec<usize> = (0..PLACES.len()).collect();
    order.sort_by_cached_key(|index| folded_text(&place_name(PLACES[*index].0, catalog)));
    order
}

/// The cities `query` names, in `catalog`'s order: each whose shown or
/// typed names, in any language Hexway speaks, hold it; every city for no
/// query.
pub(super) fn cities_matching(query: &str, catalog: &Catalog) -> Vec<usize> {
    let needle = folded_text(query.trim());
    let languages: Vec<&Catalog> = offered_languages().filter_map(Catalog::bundled).collect();
    cities_in_order(catalog)
        .into_iter()
        .filter(|index| {
            needle.is_empty()
                || languages.iter().any(|language| {
                    let entry = language.text(PLACES[*index].0);
                    entry.split(['|', ',']).any(|name| folded_text(name.trim()).contains(&needle))
                })
        })
        .collect()
}

/// The cell of the `slot`th city shown, in `bounds`.
fn cell(bounds: LogicalRect, slot: usize) -> LogicalRect {
    let width = (bounds.width() - GAP * (ACROSS - 1) as f32) / ACROSS as f32;
    let left = bounds.left + (slot % ACROSS) as f32 * (width + GAP);
    let top = bounds.top + (slot / ACROSS) as f32 * ROW;
    LogicalRect { left, top, right: left + width, bottom: top + BUTTON }
}

impl SettingsView {
    /// Draw the cities, narrowed to what the place field holds.
    pub(super) fn draw_world_cities(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let catalog = self.catalog;
        let query = self.field.as_ref().filter(|field| field.row == Some(RowId::WorldPlace)).map(|field| field.edit.text().to_owned());
        let shown = cities_matching(query.as_deref().unwrap_or(""), catalog);
        if shown.is_empty() {
            let line = LogicalRect { bottom: bounds.top + BUTTON, ..bounds };
            return context.draw_text(catalog.text(copy::WORLD_NO_CITY), TextStyle::Caption, line, palette.text_tertiary, TextAlignment::Leading);
        }
        let full = self.free_world_slot().is_none();
        let clocks: Vec<String> = self
            .model
            .settings
            .world_clocks
            .iter()
            .flatten()
            .map(|clock| world_clock_name(clock.label.as_deref(), &clock.zone, catalog))
            .collect();
        for (slot, index) in shown.into_iter().enumerate() {
            let name = place_name(PLACES[index].0, catalog);
            let added = clocks.contains(&name);
            let button = RowButton {
                label: &name,
                target: line_target(RowId::WorldCities, index, 0),
                kind: ButtonKind::Plain,
                disabled: disabled || full || added,
            };
            self.draw_row_button(context, palette, cell(bounds, slot), button)?;
        }
        Ok(())
    }

    /// Add the city at `index` of the places as a world clock, as the field
    /// adds it, unless it is one already; the field lets go of what it held.
    pub(super) fn add_world_city(&mut self, index: usize) -> SettingsOutcome {
        let Some((key, _)) = PLACES.get(index) else {
            return SettingsOutcome::unchanged();
        };
        if self.field.as_ref().is_some_and(|field| field.row == Some(RowId::WorldPlace)) {
            self.field = None;
        }
        self.note = self.note.take().filter(|(row, _)| *row != RowId::WorldPlace);
        let shown = place_name(*key, self.catalog);
        let clocks = self.model.settings.world_clocks.iter().flatten();
        if clocks.map(|clock| world_clock_name(clock.label.as_deref(), &clock.zone, self.catalog)).any(|name| name == shown) {
            return SettingsOutcome::redraw(true);
        }
        let name = place_name(*key, Catalog::english());
        self.apply_place_field(&name).unwrap_or_else(|| SettingsOutcome::redraw(true))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::super::SettingsView;
    use super::super::super::outcome::SettingsAction;
    use super::super::super::rows::RowId;
    use super::super::super::target::Target;
    use super::super::super::test_model::model;
    use super::{ACROSS, cities_height, cities_in_order, cities_matching};
    use crate::config::{BarStyle, Edit, WorldClock};
    use crate::locale::Catalog;
    use crate::ui::copy::{PLACES, place_name};
    use std::time::Instant;

    fn names(indices: &[usize], catalog: &Catalog) -> Vec<String> {
        indices.iter().map(|index| place_name(PLACES[*index].0, catalog)).collect()
    }

    #[test]
    fn every_city_shows_once_in_the_order_of_its_name_in_the_language_shown() {
        let english = Catalog::english();
        let order = cities_in_order(english);
        assert_eq!(order.len(), 36);
        let mut sorted = order.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 36, "each once");
        let shown = names(&order, english);
        assert_eq!(shown.first().map(String::as_str), Some("Amsterdam"));
        let french = Catalog::bundled("fr").expect("bundled");
        let french_names = names(&cities_in_order(french), french);
        let at = |name: &str| french_names.iter().position(|shown| shown == name).expect(name);
        assert!(at("Londres") < at("Madrid") && at("P\u{e9}kin") < at("Rome"), "{french_names:?}");
        assert_eq!(cities_matching("", english), order, "no query, every city");
        assert_eq!(cities_matching("   ", english), order);
    }

    #[test]
    fn the_field_narrows_them_in_either_language_ignoring_accents_and_case() {
        let english = Catalog::english();
        let french = Catalog::bundled("fr").expect("bundled");
        assert_eq!(names(&cities_matching("TOK", english), english), ["Tokyo"]);
        assert_eq!(names(&cities_matching("londres", english), english), ["London"], "a French name in English");
        assert_eq!(names(&cities_matching("pekin", french), french), ["P\u{e9}kin"], "accents ignored");
        assert_eq!(names(&cities_matching("beijing", french), french), ["P\u{e9}kin"], "an English name in French");
        assert_eq!(names(&cities_matching("shanghai", english), english), ["Beijing"], "a typed name");
        assert!(cities_matching("Atlantis", english).is_empty());
        let mont = names(&cities_matching("mont", english), english);
        assert!(mont.contains(&"Montreal".to_owned()), "{mont:?}");
    }

    fn tokyo() -> usize {
        PLACES.iter().position(|(_, zone)| *zone == "Asia/Tokyo").expect("a place")
    }

    fn added_zones(outcome: &crate::ui::settings::outcome::SettingsOutcome) -> Vec<String> {
        match &outcome.action {
            SettingsAction::Commit { edits, .. } => edits
                .iter()
                .filter_map(|edit| match edit {
                    Edit::WorldZone { zone, .. } => Some(zone.clone()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn a_click_on_a_city_adds_it_once_and_lets_the_field_go() {
        let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
        let target = Target::Line(RowId::WorldCities, tokyo() * 4);
        let added = view.activate(target, Instant::now());
        assert_eq!(added_zones(&added), ["Asia/Tokyo"]);
        let mut with_tokyo = model();
        with_tokyo.settings.world_clocks[0] = Some(WorldClock { zone: "Asia/Tokyo".to_owned(), label: None });
        let mut view = SettingsView::new(with_tokyo, BarStyle::Premium, Catalog::english());
        view.begin_field(Some(RowId::WorldPlace));
        let again = view.activate(target, Instant::now());
        assert!(added_zones(&again).is_empty(), "already a world clock");
        assert!(view.field.is_none(), "the field let go of what it held");
    }

    #[test]
    fn the_grid_keeps_room_for_every_city_three_to_a_row() {
        assert_eq!(ACROSS, 3);
        assert_eq!(cities_height(), 12.0 * 32.0);
    }
}
