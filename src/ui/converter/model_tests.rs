//! The converter's model: either field converts into the other, the field
//! typed in keeps its text, a swap trades the raw values, unreadable text and
//! a unit's refusals, the kinds' memory, and what an answer opens it on.

// -- Crate Imports --
use super::echo::echo_text;
use super::memory::ConverterMemory;
use super::model::{ConverterModel, Side};
use crate::locale::Catalog;
use crate::ui::start::Prefill;
use crate::ui::start::converter_core::{UnitRef, convert, shown, unit_named};
use crate::render::theme::Rgb8;

fn unit(id: &str) -> UnitRef {
    unit_named(id).unwrap_or_else(|| panic!("no unit {id}"))
}

fn catalog(tag: &str) -> &'static Catalog {
    Catalog::bundled(tag).expect("bundled")
}

/// What Start hands over for `value` `from` in `to`.
fn asked(value: f64, from: &str, to: Option<&str>) -> Prefill {
    let from = unit(from);
    Prefill::Unit { category: from.category(), from, to: to.map(unit), value, dpi: None }
}

/// The model opened on `from` and `to`, From reading one.
fn opened(from: &str, to: &str, catalog: &Catalog) -> ConverterModel {
    let mut model = ConverterModel::opened(ConverterMemory::default(), catalog).expect("a model");
    assert!(model.prefill(&asked(1.0, from, Some(to)), catalog));
    model
}

/// Type `text` into `side` a character at a time, over what it held.
fn typed(model: &mut ConverterModel, side: Side, text: &str, catalog: &Catalog) {
    model.edit(side, catalog, |edit| edit.select_all());
    for character in text.chars() {
        model.edit(side, catalog, |edit| edit.insert(&character.to_string()));
        let so_far = model.field(side).text().to_owned();
        assert!(text.starts_with(&so_far), "the field typed in keeps its text: {so_far:?} typing {text:?}");
    }
}

fn texts(model: &ConverterModel) -> (String, String) {
    (model.field(Side::From).text().to_owned(), model.field(Side::To).text().to_owned())
}

#[test]
fn the_window_opens_on_one_kilometre_in_miles() {
    let english = catalog("en");
    let model = ConverterModel::opened(ConverterMemory::default(), english).expect("a model");
    assert_eq!((model.unit(Side::From), model.unit(Side::To)), (unit("km"), unit("mi")));
    assert_eq!(texts(&model), ("1".to_owned(), "0.621371".to_owned()));
    assert!(model.field(Side::From).selects_all(), "typing replaces it");
    assert_eq!(model.copy_text(english).as_deref(), Some("0.621371 mi"));
}

#[test]
fn either_field_converts_into_the_other_and_keeps_its_own_text() {
    let english = catalog("en");
    let mut model = opened("km", "mi", english);
    typed(&mut model, Side::From, "1.50", english);
    assert_eq!(texts(&model), ("1.50".to_owned(), "0.932057".to_owned()), "never reformatted to 1.5");
    typed(&mut model, Side::To, "10", english);
    assert_eq!(texts(&model), ("16.0934".to_owned(), "10".to_owned()));
    assert_eq!(model.value(Side::From), convert(10.0, unit("mi"), unit("km"), 96.0));
    assert_eq!(model.copy_text(english).as_deref(), Some("10 mi"), "the result is always To's");
    let french = catalog("fr");
    let mut model = opened("km", "mi", french);
    typed(&mut model, Side::From, "1,5", french);
    assert_eq!(texts(&model), ("1,5".to_owned(), "0,932057".to_owned()));
    assert_eq!(model.copy_text(french).as_deref(), Some("0,932057 mi"));
    typed(&mut model, Side::From, "2 000", french);
    assert_eq!(model.value(Side::From), Some(2000.0), "spaces are left out");
}

#[test]
fn a_swap_trades_the_raw_values_so_two_swaps_come_back_exactly() {
    let english = catalog("en");
    let mut model = opened("km", "mi", english);
    typed(&mut model, Side::From, "5", english);
    let before = (model.value(Side::From), model.value(Side::To));
    model.swap(english);
    assert_eq!((model.unit(Side::From), model.unit(Side::To)), (unit("mi"), unit("km")));
    assert_eq!((model.value(Side::From), model.value(Side::To)), (before.1, before.0), "traded as they are");
    assert_eq!(texts(&model), ("3.10686".to_owned(), "5".to_owned()));
    assert_eq!(model.copy_text(english).as_deref(), Some("5 km"), "back to exactly 5 km");
    model.swap(english);
    assert_eq!((model.value(Side::From), model.value(Side::To)), before);
    assert_eq!(texts(&model), ("5".to_owned(), "3.10686".to_owned()));
    // A unit stepped after a swap converts the raw value, not its six figures.
    let raw = model.value(Side::From).expect("a value");
    assert!(model.step_unit(Side::To, 1, english));
    assert_eq!(model.value(Side::From), Some(raw));
    assert_eq!(model.value(Side::To), convert(raw, unit("km"), model.unit(Side::To), 96.0));
}

#[test]
fn a_swap_without_a_value_moves_the_text_typed_to_from() {
    let english = catalog("en");
    let mut model = opened("km", "mi", english);
    typed(&mut model, Side::To, "abc", english);
    assert!(model.is_unreadable(Side::To));
    model.swap(english);
    assert_eq!(texts(&model), ("abc".to_owned(), "-".to_owned()));
    assert!(model.is_unreadable(Side::From) && !model.is_unreadable(Side::To));
}

#[test]
fn minus_forty_is_the_same_in_celsius_and_fahrenheit() {
    let english = catalog("en");
    let mut model = opened("c", "f", english);
    typed(&mut model, Side::From, "-40", english);
    assert_eq!(texts(&model), ("-40".to_owned(), "-40".to_owned()));
    assert_eq!(model.copy_text(english).as_deref(), Some("-40 \u{b0}F"));
    typed(&mut model, Side::To, "-40", english);
    assert_eq!(model.field(Side::From).text(), "-40");
}

#[test]
fn what_a_unit_refuses_shows_a_dash_and_copies_nothing_without_an_outline() {
    let english = catalog("en");
    let mut model = opened("l100", "mpg_us", english);
    typed(&mut model, Side::From, "0", english);
    assert_eq!(model.field(Side::To).text(), "-");
    assert_eq!(model.copy_text(english), None);
    assert!(!model.is_unreadable(Side::From), "a number, only one the unit has no value for");
    let mut marks = opened("gas_mark", "c", english);
    typed(&mut marks, Side::From, "11", english);
    assert_eq!(marks.field(Side::To).text(), "-", "off the table");
}

#[test]
fn a_gas_mark_shows_as_ovens_print_it_in_its_field_in_copy_and_in_the_echo() {
    let english = catalog("en");
    let mut model = opened("f", "gas_mark", english);
    typed(&mut model, Side::From, "225", english);
    assert_eq!(model.field(Side::To).text(), "1/4");
    assert_eq!(model.copy_text(english).as_deref(), Some("gas mark 1/4"));
    model.swap(english);
    assert_eq!(texts(&model), ("1/4".to_owned(), "225".to_owned()));
    assert_eq!(model.value(Side::From), Some(0.25));
    let marks = opened("gas_mark", "c", english);
    assert!(echo_text(&marks, english).starts_with("gas mark\u{a0}1 = "), "{}", echo_text(&marks, english));
}

#[test]
fn a_sign_or_a_decimal_mark_alone_is_a_number_begun_not_an_unreadable_one() {
    let english = catalog("en");
    let mut model = opened("c", "f", english);
    model.edit(Side::From, english, |edit| edit.select_all());
    for (key, to) in [('-', ""), ('4', "24.8"), ('0', "-40")] {
        model.edit(Side::From, english, |edit| edit.insert(&key.to_string()));
        assert!(!model.is_unreadable(Side::From), "after {key}");
        assert_eq!(model.field(Side::To).text(), to, "after {key}");
    }
    for begun in ["-", "+", ".", "-."] {
        typed(&mut model, Side::From, begun, english);
        assert!(!model.is_unreadable(Side::From), "{begun}");
        assert_eq!((model.field(Side::To).text(), model.copy_text(english)), ("", None), "{begun}");
    }
    typed(&mut model, Side::From, ",", english);
    assert!(model.is_unreadable(Side::From), "a comma is no decimal mark in English");
    let french = catalog("fr");
    let mut model = opened("c", "f", french);
    typed(&mut model, Side::From, ",", french);
    assert!(!model.is_unreadable(Side::From));
    assert_eq!(model.field(Side::To).text(), "");
}

#[test]
fn a_data_size_echoes_which_units_it_is_in_in_both_languages() {
    let english = catalog("en");
    let echo = |from: &str, to: &str, catalog: &Catalog| echo_text(&opened(from, to, catalog), catalog);
    assert_eq!(echo("gb", "gib", english), "1\u{a0}GB = 0.931323\u{a0}GiB (decimal and binary units)");
    assert_eq!(echo("gb", "mb", english), "1\u{a0}GB = 1000\u{a0}MB (decimal units)");
    assert_eq!(echo("gib", "mib", english), "1\u{a0}GiB = 1024\u{a0}MiB (binary units)");
    assert_eq!(echo("km", "mi", english), "1\u{a0}km = 0.621371\u{a0}mi", "no note past data");
    let french = catalog("fr");
    assert_eq!(echo("gb", "gib", french), "1\u{a0}Go = 0,931323\u{a0}Gio (unit\u{e9}s d\u{e9}cimales et binaires)");
}

#[test]
fn a_gas_mark_reads_a_quarter_and_a_half_and_nothing_else_does() {
    let english = catalog("en");
    let mut model = opened("gas_mark", "c", english);
    typed(&mut model, Side::From, "1/4", english);
    assert_eq!(model.value(Side::From), Some(0.25));
    let celsius = convert(0.25, unit("gas_mark"), unit("c"), 96.0).expect("a temperature");
    assert_eq!(model.field(Side::To).text(), shown(celsius, english));
    typed(&mut model, Side::From, "1/2", english);
    assert_eq!(model.value(Side::From), Some(0.5));
    let mut length = opened("km", "mi", english);
    typed(&mut length, Side::From, "1/4", english);
    assert!(length.is_unreadable(Side::From), "a fraction is a gas mark's only");
}

#[test]
fn unreadable_text_outlines_its_field_and_empty_text_empties_the_other() {
    let english = catalog("en");
    let mut model = opened("km", "mi", english);
    typed(&mut model, Side::From, "12x", english);
    assert!(model.is_unreadable(Side::From));
    assert!(!model.is_unreadable(Side::To));
    assert_eq!(model.field(Side::To).text(), "-");
    assert_eq!(model.copy_text(english), None);
    model.edit(Side::From, english, |edit| edit.select_all() | edit.backspace());
    assert_eq!(texts(&model), (String::new(), String::new()));
    assert!(!model.is_unreadable(Side::From));
    assert_eq!(model.copy_text(english), None);
    // A point language reads a comma only as thousands.
    typed(&mut model, Side::From, "1,5", english);
    assert!(model.is_unreadable(Side::From));
    typed(&mut model, Side::From, "1,500", english);
    assert_eq!(model.value(Side::From), Some(1500.0));
}

#[test]
fn an_answer_sets_the_kind_both_units_the_raw_value_and_the_density() {
    let english = catalog("en");
    let mut model = ConverterModel::opened(ConverterMemory::default(), english).expect("a model");
    assert!(model.prefill(&asked(1.234_567_89, "km", Some("m")), english));
    assert_eq!(model.value(Side::From), Some(1.234_567_89), "not its six figures");
    assert_eq!(texts(&model), ("1.23457".to_owned(), "1234.57".to_owned()));
    let pixels = Prefill::Unit { category: unit("pt").category(), from: unit("pt"), to: Some(unit("px")), value: 12.0, dpi: Some(144.0) };
    assert!(model.prefill(&pixels, english));
    assert_eq!(model.dpi(), 144.0);
    assert_eq!(model.value(Side::To), convert(12.0, unit("pt"), unit("px"), 144.0));
    assert_eq!(model.memory().dpi(), 144.0, "kept for the session");
}

#[test]
fn an_answer_with_no_target_takes_the_kinds_last_or_default_unit_never_its_own() {
    let english = catalog("en");
    let mut model = ConverterModel::opened(ConverterMemory::default(), english).expect("a model");
    assert!(model.prefill(&asked(10.0, "km", None), english));
    assert_eq!(model.unit(Side::To), unit("mi"), "the default");
    assert!(model.prefill(&asked(10.0, "mi", None), english));
    assert_eq!(model.unit(Side::To), unit("km"), "the pair's other unit");
    assert!(model.prefill(&asked(1.0, "kg", Some("st")), english));
    assert!(model.prefill(&asked(3.0, "lb", None), english));
    assert_eq!(model.unit(Side::To), unit("st"), "the kind's last To");
    let reopened = ConverterModel::opened(model.memory().clone(), english).expect("a model");
    assert_eq!((reopened.unit(Side::From), reopened.unit(Side::To)), (unit("lb"), unit("st")), "the last kind and pair");
}

#[test]
fn a_colour_or_a_whole_number_leaves_the_unit_page_as_it_was() {
    let english = catalog("en");
    let mut model = opened("kg", "lb", english);
    let before = model.clone();
    assert!(!model.prefill(&Prefill::Colour { rgb: Rgb8::new(242, 140, 40), alpha: 255 }, english));
    assert!(!model.prefill(&Prefill::Bases { value: 255, base: 16 }, english));
    assert_eq!(model, before);
}

#[test]
fn a_new_language_writes_the_other_field_again_and_leaves_the_typed_one() {
    let english = catalog("en");
    let mut model = opened("km", "mi", english);
    typed(&mut model, Side::From, "1.5", english);
    assert!(model.refresh(catalog("fr")));
    assert_eq!(texts(&model), ("1.5".to_owned(), "0,932057".to_owned()));
    assert!(!model.refresh(catalog("fr")), "nothing more to write");
}
