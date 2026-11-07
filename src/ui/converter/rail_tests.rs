//! The rail's rows and search as data: the order and the groups, the search
//! by name in both languages without accents, kinds before units, the rule
//! that a unit waits for its second character, the list keeping what is shown
//! in view as it scrolls, and every name fitting its row.

// -- Crate Imports --
use super::compact::Metrics;
use super::page::rail_width;
use super::rail::{Line, Rail, name_width};
use super::rail_rows::{RailGroup, RailRow, Tool, listed_categories, rail_name, rail_rows};
use super::rail_search::{Hit, Search};
use crate::locale::Catalog;
use crate::render::{RenderDevice, TextStyle};
use crate::ui::controls::TextEdit;
use crate::ui::start::converter_core::{CategoryRef, UnitRef, categories, unit_named};

fn english() -> &'static Catalog {
    Catalog::english()
}

fn french() -> &'static Catalog {
    Catalog::bundled("fr").expect("bundled")
}

fn unit(id: &str) -> UnitRef {
    unit_named(id).unwrap_or_else(|| panic!("no unit {id}"))
}

fn kind(id: &str) -> CategoryRef {
    unit(id).category()
}

/// A search for `query` typed into an empty box.
fn searched(query: &str, catalog: &Catalog) -> Search {
    let mut search = Search::default();
    search.edit(catalog, |edit: &mut TextEdit| edit.insert(query));
    search
}

#[test]
fn the_rail_lists_every_kind_once_in_five_groups() {
    let rows = rail_rows();
    let mut groups: Vec<(RailGroup, usize)> = Vec::new();
    for row in &rows {
        match row {
            RailRow::Header(group) => groups.push((*group, 0)),
            _ => groups.last_mut().expect("a header first").1 += 1,
        }
    }
    use RailGroup::{Everyday, Light, Radiation, Science, Tools};
    assert_eq!(groups, [(Everyday, 9), (Science, 7), (Radiation, 4), (Light, 4), (Tools, 2)]);
    assert_eq!(rows[rows.len() - 2..], [RailRow::Tool(Tool::Colour), RailRow::Tool(Tool::Bases)]);
    let listed = listed_categories();
    let all = categories();
    assert_eq!(listed.len(), all.len());
    assert!(all.iter().all(|category| listed.iter().filter(|other| *other == category).count() == 1));
    assert_eq!(listed[..3], [kind("km"), kind("m2"), kind("l")]);
    assert_eq!(listed[9..12], [kind("kcal"), kind("kw"), kind("bar")]);
}

#[test]
fn the_search_ignores_accents_and_case_and_reads_both_languages() {
    for catalog in [english(), french()] {
        let tag = catalog.tag();
        assert!(searched("reaumur", catalog).hits().contains(&Hit::Unit(unit("reaumur"))), "{tag} reaumur");
        assert!(searched("REAUMUR", catalog).hits().contains(&Hit::Unit(unit("reaumur"))), "{tag} case");
        assert_eq!(searched("energie", catalog).hits().first(), Some(&Hit::Category(kind("kcal"))), "{tag} energie");
        assert_eq!(searched("energy", catalog).hits().first(), Some(&Hit::Category(kind("kcal"))), "{tag} energy");
        assert!(searched("banane", catalog).hits().contains(&Hit::Unit(unit("banana"))), "{tag} banane");
        assert!(searched("banana", catalog).hits().contains(&Hit::Unit(unit("banana"))), "{tag} banana");
        for micro in ["\u{b5}m", "\u{3bc}m", "um"] {
            assert!(searched(micro, catalog).hits().contains(&Hit::Unit(unit("um"))), "{tag} {micro:?}");
        }
        assert!(searched("zzq", catalog).hits().is_empty(), "{tag} no match");
        assert!(searched("   ", catalog).hits().is_empty(), "{tag} blank");
    }
}

#[test]
fn the_search_finds_a_kind_by_the_short_name_the_rail_shows() {
    assert_eq!(searched("dose equiv", english()).hits().first(), Some(&Hit::Category(kind("msv"))));
    assert_eq!(searched("consommation", english()).hits().first(), Some(&Hit::Category(kind("mpg_us"))));
}

#[test]
fn kinds_come_before_units_and_the_best_match_first() {
    let search = searched("ang", english());
    assert_eq!(search.hits().first(), Some(&Hit::Category(kind("deg"))), "Angle");
    let first_unit = search.hits().iter().position(|hit| matches!(hit, Hit::Unit(_))).expect("units");
    assert!(search.hits()[..first_unit].iter().all(|hit| matches!(hit, Hit::Category(_))));
    assert!(search.hits()[first_unit..].iter().all(|hit| matches!(hit, Hit::Unit(_))), "no kind after a unit");
    assert!(search.hits().len() <= 40);
}

#[test]
fn nothing_is_followed_before_the_second_character() {
    for catalog in [english(), french()] {
        for letter in ["s", "c", "i", "f", "a", "y", "t", "z"] {
            let one = searched(letter, catalog);
            assert!(!one.hits().is_empty(), "{letter} still lists hits");
            assert_eq!(one.following(), None, "{} {letter}", catalog.tag());
        }
    }
    assert_eq!(searched("sm", english()).following(), Some(Hit::Unit(unit("smoot"))));
    assert_eq!(searched("temp", english()).following(), Some(Hit::Category(kind("c"))));
}

#[test]
fn an_exact_unit_is_followed_over_a_kind_that_only_holds_the_text() {
    let cases = [("mi", "mi"), ("min", "min"), ("in", "in"), ("ha", "ha"), ("lux", "lux")];
    for (query, id) in cases {
        assert_eq!(searched(query, english()).following(), Some(Hit::Unit(unit(id))), "en {query}");
    }
    for (query, id) in [("min", "min"), ("ha", "ha")] {
        assert_eq!(searched(query, french()).following(), Some(Hit::Unit(unit(id))), "fr {query}");
    }
    let lux = searched("lux", english());
    assert_eq!(lux.chosen(), Some(Hit::Unit(unit("lux"))), "taken by Enter too");
    assert!(matches!(lux.hits()[lux.highlighted()], Hit::Unit(_)), "and highlighted");
    assert!(matches!(lux.hits()[0], Hit::Category(_)), "the kinds are still listed first");
}

#[test]
fn a_name_in_another_language_still_finds_its_kind() {
    // "Surface" is French for Area.
    assert!(searched("surf", english()).hits().contains(&Hit::Category(kind("m2"))));
    assert!(searched("speed", french()).hits().contains(&Hit::Category(kind("kmh"))));
}

#[test]
fn kinds_that_start_with_the_text_come_before_the_one_that_holds_it() {
    let search = searched("lum", english());
    let place = |id: &str| search.hits().iter().position(|hit| *hit == Hit::Category(kind(id))).expect(id);
    let (intensity, luminance, flux, illuminance) = (place("cd"), place("nit"), place("lm"), place("lux"));
    assert!(intensity.max(luminance).max(flux) < illuminance);
}

#[test]
fn stepping_the_highlight_stops_at_the_ends_and_a_new_text_starts_at_the_top() {
    let mut search = searched("ang", english());
    let last = search.hits().len() - 1;
    assert!(!search.step(-1), "already first");
    assert!(search.step(1));
    assert_eq!(search.highlighted(), 1);
    assert!(search.step(isize::MAX / 2) && search.highlighted() == last);
    assert!(!search.step(1));
    search.edit(english(), |edit| edit.insert("l"));
    assert_eq!(search.highlighted(), 0);
    assert!(search.clear());
    assert!(!search.is_active() && search.hits().is_empty());
}

#[test]
fn the_list_brings_what_is_shown_into_view_on_a_tall_and_a_short_window() {
    // The room under the search box: 400 less the list's top, and 360 less it.
    for (height, room) in [(400.0_f32, 316.0_f32), (360.0, 286.0)] {
        for category in listed_categories() {
            let rail = Rail::new();
            let lines = rail.lines(Metrics::of(height));
            let (scroll, limit) = rail.settled(&lines, Line::Category(category), room);
            let shown = lines.iter().find(|placed| placed.line == Line::Category(category)).expect("listed");
            assert!(scroll >= 0.0 && scroll <= limit, "{scroll} of {limit}");
            assert!(shown.top >= scroll && shown.bottom <= scroll + room, "{:?} at {room}", shown);
        }
    }
    let mut rail = Rail::new();
    let lines = rail.lines(Metrics::of(400.0));
    let last = *listed_categories().last().expect("a last kind");
    let (down, limit) = rail.settled(&lines, Line::Category(last), 316.0);
    assert!(limit > 0.0 && down > 0.0, "the last kind needs a scroll");
    rail.settle(down, limit);
    rail.reveal();
    let first = listed_categories()[0];
    assert_eq!(rail.settled(&lines, Line::Category(first), 316.0).0, 0.0, "back to the top shows the group header");
}

#[test]
fn the_wheel_scrolls_within_the_list_and_never_past_its_ends() {
    let mut rail = Rail::new();
    let lines = rail.lines(Metrics::of(400.0));
    let (scroll, limit) = rail.settled(&lines, Line::Category(listed_categories()[0]), 200.0);
    rail.settle(scroll, limit);
    assert!(limit > 0.0);
    assert!(!rail.scroll_by(-1.0), "already at the top");
    assert!(rail.scroll_by(1.0));
    assert!(rail.scroll_by(1000.0));
    assert!(!rail.scroll_by(1.0), "at the end");
    assert!(rail.scroll_by(-1000.0));
}

#[test]
fn a_search_lists_headers_over_its_kinds_and_units_and_says_so_when_it_finds_nothing() {
    let mut rail = Rail::new();
    rail.search.edit(english(), |edit| edit.insert("ang"));
    let lines = rail.lines(Metrics::of(400.0));
    let headings: Vec<Line> = lines.iter().map(|placed| placed.line).filter(|line| matches!(line, Line::Header(_))).collect();
    assert_eq!(headings.len(), 2, "Categories then Units");
    assert!(lines.windows(2).all(|pair| pair[0].bottom <= pair[1].top), "lines do not overlap");
    let mut nothing = Rail::new();
    nothing.search.edit(english(), |edit| edit.insert("zzq"));
    assert_eq!(nothing.lines(Metrics::of(400.0)).iter().map(|placed| placed.line).collect::<Vec<_>>(), [Line::NoMatch]);
}

#[test]
fn every_rail_name_fits_its_row_in_english_and_french() {
    let device = RenderDevice::new().expect("a render device");
    device
        .draw_pixels(560, 400, |context| {
            for tag in ["en", "fr"] {
                let catalog = Catalog::bundled(tag).expect("bundled");
                // The rail at the window's minimum width is the narrowest.
                let room = name_width(rail_width(560.0));
                for category in listed_categories() {
                    let name = rail_name(category, catalog);
                    let width = context.measure_text(name, TextStyle::Body).width;
                    assert!(width <= room, "{tag} {name} is {width} wide");
                }
                for tool in [Tool::Colour, Tool::Bases] {
                    let name = catalog.text(tool.name());
                    let width = context.measure_text(name, TextStyle::Body).width;
                    assert!(width <= room, "{tag} {name} is {width} wide");
                }
            }
            Ok(())
        })
        .expect("measured");
}
