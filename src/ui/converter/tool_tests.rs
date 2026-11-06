//! The Tools pages and the pixel density field as data: the rail's search
//! finding the pages by name and by alias in both languages, Ctrl+Up and
//! Down walking onto them and off, what an answer in Start opens them on, the
//! density field's range and what a refused density takes away.

// -- Crate Imports --
use super::compact::Metrics;
use super::echo::echo_text;
use super::memory::ConverterMemory;
use super::model::{ConverterModel, Side};
use super::rail::{Heading, Line, Rail};
use super::rail_rows::Tool;
use super::rail_search::{Hit, Search};
use super::tip::ConverterTipOwner;
use super::window::{ConverterState, ConverterTarget};
use crate::locale::{Catalog, TextKey};
use crate::render::LogicalRect;
use crate::render::theme::Rgb8;
use crate::ui::start::Prefill;
use crate::ui::start::converter_core::{DEFAULT_DPI, UnitRef, unit_named};

fn english() -> &'static Catalog {
    Catalog::english()
}

fn french() -> &'static Catalog {
    Catalog::bundled("fr").expect("bundled")
}

fn unit(id: &str) -> UnitRef {
    unit_named(id).unwrap_or_else(|| panic!("no unit {id}"))
}

fn window(catalog: &Catalog) -> ConverterState {
    ConverterState::new(ConverterModel::opened(ConverterMemory::default(), catalog).expect("a model"))
}

/// The model converting 12 pt into pixels.
fn pixels(catalog: &Catalog) -> ConverterModel {
    let (points, pixel) = (unit("pt"), unit("px"));
    let mut model = ConverterModel::opened(ConverterMemory::default(), catalog).expect("a model");
    let asked = Prefill::Unit { category: points.category(), from: points, to: Some(pixel), value: 12.0, dpi: None };
    assert!(model.prefill(&asked, catalog));
    model
}

fn typed_density(model: &mut ConverterModel, text: &str, catalog: &Catalog) {
    model.edit_dpi(catalog, |edit| edit.select_all());
    model.edit_dpi(catalog, |edit| edit.insert(text));
}

#[test]
fn the_search_finds_the_tools_pages_by_name_and_by_alias_in_both_languages() {
    let found = |query: &str, catalog: &Catalog| {
        let mut search = Search::default();
        search.edit(catalog, |edit| edit.insert(query));
        search.hits().first().copied()
    };
    for (query, catalog, tool) in [
        ("colour", english(), Tool::Colour),
        ("COLOR", english(), Tool::Colour),
        ("couleur", english(), Tool::Colour),
        ("Couleur", french(), Tool::Colour),
        ("hsl", english(), Tool::Colour),
        ("number bases", english(), Tool::Bases),
        ("bases num", french(), Tool::Bases),
        ("binary", english(), Tool::Bases),
        ("binaire", french(), Tool::Bases),
        ("hexadecimal", english(), Tool::Bases),
    ] {
        assert_eq!(found(query, catalog), Some(Hit::Tool(tool)), "{} {query}", catalog.tag());
    }
    assert!(!matches!(found("kilo", english()), Some(Hit::Tool(_))), "a unit's name is not a page's");
}

#[test]
fn control_up_and_down_walk_the_kinds_onto_the_tools_pages_and_back() {
    let english = english();
    let mut state = window(english);
    assert_eq!(state.tools.shown(), None);
    assert!(state.go_to_end_category(true, english));
    assert_eq!(state.tools.shown(), Some(Tool::Bases), "the last row of the rail");
    assert!(state.step_category(-1, english));
    assert_eq!(state.tools.shown(), Some(Tool::Colour));
    assert!(state.step_category(-1, english));
    assert_eq!(state.tools.shown(), None, "off the Tools group onto the last kind");
    assert_eq!(state.model.category(), unit("lm").category());
    assert!(state.step_category(1, english) && state.step_category(1, english));
    assert!(!state.step_category(1, english), "stopped at the end");
    assert!(state.go_to_end_category(false, english));
    assert_eq!((state.tools.shown(), state.model.category()), (None, unit("km").category()));
}

#[test]
fn an_answer_opens_the_page_it_belongs_to_and_a_unit_answer_brings_the_unit_page_back() {
    let english = english();
    let mut state = window(english);
    let colour = Prefill::Colour { rgb: Rgb8::new(242, 140, 40), alpha: 0x80 };
    assert!(state.apply_prefill(&colour, english));
    assert_eq!(state.tools.shown(), Some(Tool::Colour));
    assert_eq!(state.row_code(0).as_deref(), Some("#F28C2880"), "the alpha comes with it");
    assert_eq!(state.row_code(2).as_deref(), Some("rgba(242, 140, 40, 0.5)"));
    assert!(state.apply_prefill(&Prefill::Bases { value: 255, base: 2 }, english));
    assert_eq!(state.tools.shown(), Some(Tool::Bases));
    assert_eq!(state.row_code(3).as_deref(), Some("FF"));
    assert_eq!(state.prefill_stop(&Prefill::Bases { value: 255, base: 2 }), super::window::ConverterTarget::Row(0), "the row it was typed in");
    assert_eq!(state.prefill_stop(&Prefill::Bases { value: 255, base: 16 }), super::window::ConverterTarget::Row(3));
    let kilometre = unit("km");
    let units = Prefill::Unit { category: kilometre.category(), from: kilometre, to: None, value: 3.0, dpi: None };
    assert!(state.apply_prefill(&units, english));
    assert_eq!(state.tools.shown(), None);
    assert_eq!(state.entry_stop(), super::window::ConverterTarget::Field(Side::From));
    state.select_tool(Tool::Colour);
    assert_eq!(state.row_code(0).as_deref(), Some("#F28C2880"), "a page keeps what it held");
}

#[test]
fn the_density_field_shows_only_with_a_pixel_and_reads_one_to_9600() {
    let english = english();
    let model = ConverterModel::opened(ConverterMemory::default(), english).expect("a model");
    assert!(!model.shows_dpi(), "kilometres and miles need none");
    let mut model = pixels(english);
    assert!(model.shows_dpi());
    assert_eq!((model.dpi_field().text(), model.dpi()), ("96", DEFAULT_DPI));
    assert_eq!(model.field(Side::To).text(), "16");
    typed_density(&mut model, "144", english);
    assert_eq!((model.field(Side::To).text(), model.copy_text(english).as_deref()), ("24", Some("24 px")));
    assert_eq!(echo_text(&model, english), "1\u{a0}pt = 2\u{a0}px (144 dpi)");
    for refused in ["0", "10000", "96.5", "abc"] {
        typed_density(&mut model, refused, english);
        assert!(model.is_dpi_refused(), "{refused:?}");
        assert_eq!(model.copy_text(english), None, "Copy waits for a density: {refused:?}");
        assert_eq!(model.dpi(), 144.0, "the conversion keeps the last good one");
    }
    for accepted in ["1", "9600", "96"] {
        typed_density(&mut model, accepted, english);
        assert!(!model.is_dpi_refused(), "{accepted}");
        assert_eq!(model.dpi(), accepted.parse::<f64>().expect("a number"));
    }
    typed_density(&mut model, "x", english);
    assert!(model.pick_unit(Side::To, unit("mi"), english) && !model.shows_dpi());
    assert!(model.copy_text(english).is_some(), "without a pixel the density does not matter");
}

#[test]
fn the_echo_of_a_pixel_into_points_names_the_density_it_was_read_at() {
    let (points, pixel) = (unit("pt"), unit("px"));
    let mut model = ConverterModel::opened(ConverterMemory::default(), english()).expect("a model");
    let asked = Prefill::Unit { category: pixel.category(), from: pixel, to: Some(points), value: 1.0, dpi: None };
    assert!(model.prefill(&asked, english()));
    assert_eq!(echo_text(&model, english()), "1\u{a0}px = 0.75\u{a0}pt (96 dpi)");
}

#[test]
fn an_answer_with_no_pixel_in_it_leaves_the_density_alone() {
    let english = english();
    let mut model = pixels(english);
    typed_density(&mut model, "144", english);
    let (km, mi) = (unit("km"), unit("mi"));
    assert!(model.prefill(&Prefill::Unit { category: km.category(), from: km, to: Some(mi), value: 2.0, dpi: None }, english));
    assert_eq!((model.dpi(), model.dpi_field().text()), (144.0, "144"));
}

#[test]
fn the_cmyk_row_of_the_colour_page_carries_the_note_as_its_tip_and_no_other_row_does() {
    let english = english();
    let mut state = window(english);
    state.select_tool(Tool::Colour);
    let anchor = LogicalRect::default();
    let tip = state.tip_at(ConverterTarget::Row(5), anchor, english).expect("a tip");
    assert_eq!((tip.owner, tip.words), (ConverterTipOwner::Cmyk, vec![english.text(TextKey::new("answer.cmyk_note")).to_owned()]));
    assert!(state.tip_at(ConverterTarget::Row(4), anchor, english).is_none());
    state.select_tool(Tool::Bases);
    assert!(state.tip_at(ConverterTarget::Row(5), anchor, english).is_none(), "not on the Number bases page");
    assert!(state.tip_at(ConverterTarget::Row(3), anchor, english).is_none());
}

#[test]
fn a_search_for_a_tools_page_lists_it_under_the_categories_header_before_its_hit() {
    let mut rail = Rail::new();
    rail.search.edit(english(), |edit| edit.insert("colour"));
    let lines: Vec<Line> = rail.lines(Metrics::of(400.0)).iter().map(|placed| placed.line).collect();
    assert_eq!(lines[..2], [Line::Header(Heading::Categories), Line::Hit(0)]);
    assert_eq!(rail.search.hits()[0], Hit::Tool(Tool::Colour));
}

#[test]
fn an_answer_states_its_density_or_the_default_and_the_echo_names_it_in_each_language() {
    let mut model = pixels(french());
    assert_eq!(echo_text(&model, french()), "1\u{a0}pt = 1,33333\u{a0}px (96 ppp)");
    let (points, pixel) = (unit("pt"), unit("px"));
    let stated = Prefill::Unit { category: points.category(), from: points, to: Some(pixel), value: 12.0, dpi: Some(144.0) };
    assert!(model.prefill(&stated, french()));
    assert_eq!(model.dpi_field().text(), "144");
    assert_eq!(model.field(Side::To).text(), "24");
    let silent = Prefill::Unit { category: points.category(), from: points, to: Some(pixel), value: 12.0, dpi: None };
    assert!(model.prefill(&silent, french()));
    assert_eq!((model.dpi_field().text(), model.dpi()), ("96", DEFAULT_DPI));
}
