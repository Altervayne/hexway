//! The shared unit core: what it converts and writes is exactly what Start
//! answers, and what an answer hands the converter window to open on.

use super::converter_core::{
    DEFAULT_DPI, Prefill, categories, convert, dpi_in_range, read_number, read_whole, result_text, shown, unit_hits,
    unit_named, units_of, written,
};
use super::{answer, colour_answers};
use crate::locale::Catalog;
use crate::render::theme::Rgb8;

fn unit(id: &str) -> super::converter_core::UnitRef {
    unit_named(id).unwrap_or_else(|| panic!("no unit {id}"))
}

/// Start's answer to `query` equals the core's text for the same pieces, and
/// the answer opens the window on those pieces.
fn agrees(catalog: &Catalog, query: &str, value: f64, (from, to): (&str, &str), dpi: f64) {
    let (from, to) = (unit(from), unit(to));
    let found = answer(query, catalog).unwrap_or_else(|| panic!("{} {query} has no answer", catalog.tag()));
    let result = convert(value, from, to, dpi).expect("a value");
    assert_eq!(found.value, result_text(result, to, catalog), "{} {query}", catalog.tag());
    // The pins state a density only when it is not the default one.
    let stated = (dpi != DEFAULT_DPI).then_some(dpi);
    let expected = Prefill::Unit { category: from.category(), from, to: Some(to), value, dpi: stated };
    assert_eq!(found.open_with, Some(expected), "{} {query}", catalog.tag());
}

#[test]
fn the_core_writes_what_start_answers_across_the_categories() {
    let english = Catalog::english();
    let pins = [
        ("10 km in mi", 10.0, ("km", "mi")),
        ("72 f to c", 72.0, ("f", "c")),
        ("-40 c to f", -40.0, ("c", "f")),
        ("0 c in k", 0.0, ("c", "k")),
        ("5 kg -> lb", 5.0, ("kg", "lb")),
        ("100 kmh in mph", 100.0, ("kmh", "mph")),
        ("12 in in cm", 12.0, ("in", "cm")),
        ("1 acre in m2", 1.0, ("acre", "m2")),
        ("2 l in us gal", 2.0, ("l", "gal_us")),
        ("90 min in h", 90.0, ("min", "h")),
        ("1 GB in MB", 1.0, ("gb", "mb")),
        ("1 gib in mib", 1.0, ("gib", "mib")),
        ("1 kwh in kcal", 1.0, ("kwh", "kcal")),
        ("1 atm in hpa", 1.0, ("atm", "hpa")),
        ("180 deg in rad", 180.0, ("deg", "rad")),
        ("gas mark 4 in c", 4.0, ("gas_mark", "c")),
        ("350 f in gas mark", 350.0, ("f", "gas_mark")),
        ("1 c in c", 1.0, ("c", "c")),
        ("1 C in F", 1.0, ("c", "f")),
        ("1 TB in GiB", 1.0, ("tb", "gib")),
        ("1 kgf in lbf", 1.0, ("kgf", "lbf")),
    ];
    for (query, value, units) in pins {
        agrees(english, query, value, units, 96.0);
    }
    agrees(english, "12 pt in px at 144 dpi", 12.0, ("pt", "px"), 144.0);
    agrees(english, "12 pt in px", 12.0, ("pt", "px"), 96.0);
    let french = Catalog::bundled("fr").expect("bundled");
    agrees(french, "1,5 Go en Mo", 1.5, ("gb", "mb"), 96.0);
    agrees(french, "10 km en mi", 10.0, ("km", "mi"), 96.0);
    agrees(french, "72 f en c", 72.0, ("f", "c"), 96.0);
}

#[test]
fn the_core_refuses_what_start_refuses() {
    let english = Catalog::english();
    assert_eq!(convert(0.0, unit("l100"), unit("mpg_us"), 96.0), None, "a fuel economy of zero");
    assert_eq!(convert(11.0, unit("gas_mark"), unit("c"), 96.0), None, "a gas mark off the table");
    assert_eq!(convert(1.0, unit("px"), unit("pt"), 0.0), None, "a density out of range");
    assert!(answer("11 gas mark in c", english).is_none());
    assert!(answer("12 pt in px at 0 dpi", english).is_none());
}

#[test]
fn the_lists_cover_the_table_in_the_order_a_picker_shows() {
    let kinds = categories();
    assert_eq!(kinds.len(), 24);
    let listed: usize = kinds.iter().map(|&kind| units_of(kind).len()).sum();
    let every: usize = super::unit_table::units().len();
    assert_eq!(listed, every, "every unit sits in exactly one kind");
    for kind in kinds {
        let members = units_of(kind);
        assert!(members.iter().all(|member| member.category() == kind));
        assert!(Catalog::english().text(kind.name()).len() > 1);
    }
    let length = units_of(categories()[0]);
    let metres = length.iter().position(|&member| member == unit("m")).expect("listed");
    let kilometres = length.iter().position(|&member| member == unit("km")).expect("listed");
    assert!(metres < kilometres, "smaller first within a group");
}

/// The kind of `id`'s groups in the order its picker lists them, by the
/// ending of each header's key.
fn group_order(id: &str) -> Vec<&'static str> {
    let mut order: Vec<&'static str> = Vec::new();
    for member in units_of(unit(id).category()) {
        let name = member.group_name().key().strip_prefix("unit.group.").expect("a group key");
        if !order.contains(&name) {
            order.push(name);
        }
    }
    order
}

#[test]
fn each_kind_lists_its_groups_in_the_order_the_mockup_gives() {
    assert_eq!(group_order("km"), ["metric", "small", "planck", "imperial", "astronomy", "typography", "historical", "fun"]);
    assert_eq!(group_order("m2"), ["metric", "imperial", "small", "historical", "fun"]);
    assert_eq!(group_order("l"), ["metric", "kitchen", "imperial", "customary", "historical", "fun"]);
    assert_eq!(group_order("kg"), ["metric", "imperial", "gems", "historical", "atomic", "planck", "astronomy"]);
    assert_eq!(group_order("c"), ["common", "absolute", "historical", "oven", "planck"]);
    assert_eq!(group_order("kmh"), ["metric", "imperial", "physics", "fun"]);
    assert_eq!(group_order("h"), ["si", "common", "calendar", "astronomy", "fun", "planck"]);
    assert_eq!(group_order("gb"), ["decimal", "binary", "bits"]);
    assert_eq!(group_order("kcal"), ["si", "heat", "electrical", "mechanical", "cgs", "atomic", "explosive", "planck", "fun"]);
    assert_eq!(group_order("bar"), ["si", "customary", "medical", "weather"]);
    assert_eq!(group_order("mpg_us"), ["metric", "customary"]);
    let ids = |kind: &str| units_of(unit(kind).category()).into_iter().map(|member| member.id()).collect::<Vec<_>>();
    assert_eq!(ids("c")[..3], ["c", "f", "k"], "a scale with an offset keeps the table's order");
}

#[test]
fn every_unit_reads_through_its_handle_with_a_symbol_a_name_and_a_group() {
    let english = Catalog::english();
    for kind in categories() {
        for member in units_of(kind) {
            assert_eq!(unit_named(member.id()), Some(member));
            assert!(!member.symbol(english).is_empty(), "{}", member.id());
            assert!(!english.text(member.name()).is_empty() && !english.text(member.plural()).is_empty());
            let niche = member.is_historical() || member.is_approximate() || member.is_convention();
            assert!(!niche || member.tip().is_some(), "{}: a niche unit with no tooltip", member.id());
            assert!(!english.text(member.group_name()).is_empty());
            assert_eq!(member.is_pixel(), member.id() == "px");
            assert_eq!(member.is_table(), member.id() == "gas_mark");
        }
    }
    assert!(unit("bigmac_2010").is_brand());
    assert_eq!(DEFAULT_DPI, 96.0);
    assert!(dpi_in_range(DEFAULT_DPI) && !dpi_in_range(0.0) && !dpi_in_range(10_000.0));
}

#[test]
fn the_unit_search_finds_symbols_and_names_in_both_languages_without_accents() {
    let english = Catalog::english();
    let french = Catalog::bundled("fr").expect("bundled");
    assert_eq!(unit_hits("kilometre", english).first().copied(), Some(unit("km")));
    assert!(unit_hits("KILOMETRE", english).contains(&unit("km")), "case does not matter");
    assert!(unit_hits("kilometre", french).contains(&unit("km")), "English names work in French");
    assert!(unit_hits("zzzz", english).is_empty());
    assert!(unit_hits("  ", english).is_empty());
    let degrees = unit_hits("celsius", english);
    assert!(degrees.contains(&unit("c")));
}

#[test]
fn numbers_are_read_and_shown_as_start_does() {
    let english = Catalog::english();
    let french = Catalog::bundled("fr").expect("bundled");
    assert_eq!(read_number("1,000 m", english), Some((1000.0, " m")));
    assert_eq!(read_number("1,5 m", french), Some((1.5, " m")));
    assert_eq!(read_number("-3.5kg", english), Some((-3.5, "kg")));
    assert_eq!(read_number("km", english), None);
    assert_eq!(shown(3.106_856_2, english), "3.10686");
    assert_eq!(shown(3.106_856_2, french), "3,10686");
    assert_eq!(shown(1.0e-7, english), "1 x 10^-7");
}

#[test]
fn whole_numbers_are_read_and_written_in_their_base() {
    let english = Catalog::english();
    assert_eq!(read_whole("ff hex", english), Some((255, 16)));
    assert_eq!(read_whole("0b1010", english), Some((10, 2)));
    assert_eq!(read_whole("255", english), Some((255, 10)));
    assert_eq!(read_whole("2 ff", english), None);
    assert_eq!(written(255, 2), "11111111");
    assert_eq!(written(255, 16), "FF");
    assert_eq!(written(u64::MAX, 10), "18446744073709551615");
}

#[test]
fn unit_colour_and_base_answers_open_the_window_and_the_others_do_not() {
    let english = Catalog::english();
    let found = answer("10 km in mi", english).expect("an answer");
    assert!(matches!(found.open_with, Some(Prefill::Unit { value, .. }) if value == 10.0));
    let (card, _) = colour_answers("#F28C2880", english).remove(0);
    assert_eq!(card.open_with, Some(Prefill::Colour { rgb: Rgb8::new(242, 140, 40), alpha: 128 }));
    assert_eq!(
        answer("255 in hex", english).and_then(|found| found.open_with),
        Some(Prefill::Bases { value: 255, base: 10 })
    );
    assert_eq!(
        answer("ff hex to dec", english).and_then(|found| found.open_with),
        Some(Prefill::Bases { value: 255, base: 16 })
    );
    for query in ["2 + 3", "15% of 80", "(2 + 3) * 4"] {
        assert_eq!(answer(query, english).expect("an answer").open_with, None, "{query}");
    }
}

#[test]
fn a_stated_density_rides_with_the_answer_and_its_card_equals_the_window_s_figure() {
    let english = Catalog::english();
    let found = answer("12 pt in px at 144 dpi", english).expect("an answer");
    assert!(matches!(found.open_with, Some(Prefill::Unit { dpi: Some(dpi), .. }) if dpi == 144.0));
    let (pt, px) = (unit("pt"), unit("px"));
    let result = convert(12.0, pt, px, 144.0).expect("a value");
    assert_eq!(found.value, result_text(result, px, english));
    let plain = answer("12 pt in px", english).expect("an answer");
    assert!(matches!(plain.open_with, Some(Prefill::Unit { dpi: None, .. })));
}

#[test]
fn an_answer_hands_over_the_raw_value_not_the_six_figures_shown() {
    let found = answer("1.23456789 km in m", Catalog::english()).expect("an answer");
    assert_eq!(found.value, "1234.57\u{a0}m");
    assert!(matches!(found.open_with, Some(Prefill::Unit { value, .. }) if value == 1.234_567_89));
}
