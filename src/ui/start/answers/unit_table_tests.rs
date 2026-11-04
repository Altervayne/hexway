//! The unit table as data: its counts, every unit's round trip to its kind's
//! base, every kind's units converting into each other, the affine, inverse
//! and table conversions, the factor identities, and the names and tooltips
//! every unit carries.

use super::unit_table::{
    APPROXIMATE, BRAND, CATEGORIES, CONVENTION, Category, Context, Conv, Group, HISTORICAL, LEGACY,
    Unit, units,
};
use crate::locale::{Catalog, offered_languages};

fn unit(id: &str) -> &'static Unit {
    units().iter().find(|unit| unit.id() == id).unwrap_or_else(|| panic!("no unit {id}"))
}

fn kelvin_of(unit_id: &str, value: f64) -> f64 {
    unit(unit_id).base_of(value, Context::default()).expect("a value")
}

fn convert(from: &str, to: &str, value: f64) -> f64 {
    let base = unit(from).base_of(value, Context::default()).expect("a value");
    unit(to).value_of(base, Context::default()).expect("a value")
}

fn close(found: f64, expected: f64, relative: f64) -> bool {
    (found - expected).abs() <= relative * expected.abs().max(found.abs())
}

#[test]
fn the_table_holds_every_unit_of_every_kind() {
    assert_eq!(units().len(), 293);
    assert_eq!(CATEGORIES.len(), 24);
    let expected = [
        46, 16, 28, 21, 11, 9, 19, 19, 24, 15, 8, 10, 7, 4, 9, 6, 4, 9, 4, 4, 5, 4, 3, 8,
    ];
    for (category, count) in CATEGORIES.iter().zip(expected) {
        let held = units().iter().filter(|unit| unit.category() == *category).count();
        assert_eq!(held, count, "{category:?}");
    }
    assert_eq!(units().iter().filter(|unit| unit.has(LEGACY)).count(), 94);
    assert_eq!(units().iter().filter(|unit| unit.has(BRAND)).count(), 2);
    assert_eq!(units().iter().filter(|unit| !unit.has(BRAND)).count(), 291);
}

#[test]
fn every_unit_has_its_own_id_and_the_kinds_are_listed_in_order() {
    let mut ids: Vec<&str> = units().iter().map(Unit::id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), units().len());
    let kinds: Vec<Category> = units().iter().map(Unit::category).collect();
    assert!(kinds.windows(2).all(|pair| pair[0] <= pair[1]), "a kind's units are together");
}

#[test]
fn every_linear_unit_returns_to_its_value_through_the_base() {
    for unit in units() {
        for value in [1.0, 3.7, 1e6, 1e-6, -12.5] {
            let context = Context::default();
            if matches!(unit.conv(), Conv::Table(_)) || (unit.category() == Category::FuelEconomy && value < 0.0) {
                continue;
            }
            let back = unit
                .base_of(value, context)
                .and_then(|base| unit.value_of(base, context))
                .unwrap_or_else(|| panic!("{} refuses {value}", unit.id()));
            let scale = value.abs().max(300.0);
            assert!((back - value).abs() <= 4.0 * f64::EPSILON * scale, "{}: {value} came back as {back}", unit.id());
        }
    }
}

#[test]
fn every_unit_of_a_kind_converts_to_every_other_of_it() {
    for category in CATEGORIES {
        let members: Vec<&Unit> = units()
            .iter()
            .filter(|unit| unit.category() == category && !matches!(unit.conv(), Conv::Table(_)))
            .collect();
        for from in &members {
            for to in &members {
                let context = Context::default();
                let value = if category == Category::Temperature { 25.0 } else { 3.0 };
                let there = from.base_of(value, context).and_then(|base| to.value_of(base, context));
                let there = there.unwrap_or_else(|| panic!("{} to {}", from.id(), to.id()));
                let back = to.base_of(there, context).and_then(|base| from.value_of(base, context));
                let back = back.unwrap_or_else(|| panic!("{} back from {}", from.id(), to.id()));
                assert!(there.is_finite(), "{} to {}", from.id(), to.id());
                assert!(close(back, value, 1e-9), "{} to {} and back: {back}", from.id(), to.id());
            }
        }
    }
}

#[test]
fn the_factors_agree_with_the_identities_they_come_from() {
    let identities = [
        ("ly", "au", 63_241.077_084_266_28),
        ("pc", "au", 206_264.806_247_096_36),
        ("pc", "ly", 3.261_563_777_167_433_6),
        ("fb_field_us", "yd", 100.0),
        ("fb_field_us_ez", "yd", 120.0),
        ("pt", "in", 1.0 / 72.0),
        ("pica", "pt", 12.0),
        ("twip", "pt", 0.05),
        ("hand", "in", 4.0),
        ("fathom", "ft", 6.0),
        ("furlong", "ft", 660.0),
        ("league", "mi", 3.0),
        ("ah", "c_charge", 3600.0),
        ("mah", "c_charge", 3.6),
        ("rem", "msv", 10.0),
        ("tr", "btuh", 12_000.0),
        ("month", "d", 30.436_875),
        ("year", "month", 12.0),
        ("century", "year", 100.0),
        ("fortnight", "d", 14.0),
        ("jiffy", "ms", 1000.0 / 60.0),
        ("ci", "bq", 3.7e10),
        ("gal_us", "in3", 231.0),
        ("barrel_oil", "gal_us", 42.0),
        ("cord", "ft3", 128.0),
        ("acre_foot", "ft3", 43_560.0),
        ("lbf", "poundal", 32.174_049),
        ("kip", "lbf", 1000.0),
        ("tnt", "mj", 4184.0),
        ("kgf", "newton", 9.806_65),
        ("mil_nato", "arcmin", 3.375),
        ("rpm", "hz", 1.0 / 60.0),
        ("ls", "m", 299_792_458.0),
        ("ld", "ls", 86_400.0),
    ];
    for (from, to, expected) in identities {
        let found = convert(from, to, 1.0);
        assert!(close(found, expected, 1e-6), "1 {from} in {to}: {found}, not {expected}");
    }
    let exact = [("ly", "au", 63_241.077_084_266_28), ("fb_field_us", "yd", 100.0), ("ah", "c_charge", 3600.0)];
    for (from, to, expected) in exact {
        assert!(close(convert(from, to, 1.0), expected, 1e-12), "{from} in {to}");
    }
    assert!(close(convert("hp", "btuh", 1.0), 2_544.433_577_644, 1e-9), "550 ft lbf/s in BTU per hour");
}

#[test]
fn the_extremes_of_length_convert_without_overflow() {
    let smallest = convert("planck_length", "m", 1.0);
    assert!(close(smallest, 1.616_255e-35, 1e-12));
    let across = convert("gpc", "planck_length", 1.0);
    assert!(across.is_finite() && across > 1e60 && across < 2e60, "{across}");
    let back = convert("planck_length", "gpc", across);
    assert!(close(back, 1.0, 1e-12));
    assert!(convert("mpc", "planck_length", 1.0).is_finite());
    assert!(!convert("pc", "m", 1e300).is_finite(), "past f64 the result is not finite");
}

#[test]
fn only_a_whole_power_of_1024_bytes_is_binary() {
    for (id, binary) in [("kib", true), ("eib", true), ("kb", false), ("eb", false), ("bit", false), ("nibble", false)] {
        assert_eq!(unit(id).is_binary(), binary, "{id}");
    }
    assert!(units().iter().all(|unit| unit.id() != "zib" && unit.id() != "yib"), "2^70 overflows a u64");
}

#[test]
fn every_unit_has_its_names_and_every_niche_unit_its_tooltip() {
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for unit in units() {
            for (key, form) in [(unit.name(), "singular"), (unit.plural(), "plural")] {
                let text = catalog.text(key);
                assert!(!text.is_empty() && text != key.key(), "{tag}: {} has no {form}", unit.id());
            }
            let niche = unit.has(HISTORICAL | APPROXIMATE | CONVENTION)
                || matches!(unit.group(), Group::Fun | Group::Astronomy | Group::Planck | Group::Physics);
            assert!(!niche || unit.tip().is_some(), "{}: a niche unit with no tooltip", unit.id());
            if let Some(tip) = unit.tip() {
                let text = catalog.text(tip);
                assert!(!text.is_empty() && text != tip.key(), "{tag}: {} has no tooltip text", unit.id());
            }
        }
        for (key, text) in catalog.every_text().into_iter().filter(|(key, _)| key.starts_with("unit.tip.")) {
            assert!(!text.trim().is_empty() && text.trim() != "|", "{tag}: {key} is empty");
        }
        for category in CATEGORIES {
            assert_ne!(catalog.text(category.name()), category.name().key(), "{tag}: {category:?}");
        }
        for unit in units() {
            if let Some(key) = unit.group().name() {
                assert_ne!(catalog.text(key), key.key(), "{tag}: {:?}", unit.group());
            }
        }
    }
}

#[test]
fn dropping_every_brand_unit_leaves_a_consistent_table() {
    let brands: Vec<&str> = units().iter().filter(|unit| unit.has(BRAND)).map(Unit::id).collect();
    assert_eq!(brands, ["bigmac_2010", "whopper_2010"]);
    for id in brands {
        let unit = unit(id);
        assert_eq!(unit.category(), Category::Energy);
        assert!(unit.has(APPROXIMATE) && unit.has(CONVENTION) && unit.tip().is_some());
    }
    assert!(close(kelvin_of("bigmac_2010", 1.0), 540.0 * 4184.0, 1e-12));
    assert!(close(kelvin_of("whopper_2010", 1.0), 670.0 * 4184.0, 1e-12));
}

#[test]
fn a_tooltip_that_quotes_a_size_quotes_the_one_in_the_table() {
    let quoted = [
        ("rem", "0.01 Sv", "msv", 10.0),
        ("mrem", "1e-5 Sv", "usv", 10.0),
        ("ci", "3.7e10 Bq", "bq", 3.7e10),
        ("mci", "3.7e7 Bq", "bq", 3.7e7),
        ("uci", "3.7e4 Bq", "bq", 3.7e4),
        ("roentgen", "2.58e-4 C/kg", "ckg", 2.58e-4),
        ("mroentgen", "2.58e-7 C/kg", "ckg", 2.58e-7),
        ("uroentgen", "2.58e-10 C/kg", "ckg", 2.58e-10),
    ];
    let english = Catalog::english();
    for (id, text, base, factor) in quoted {
        let tip = english.text(unit(id).tip().expect("a tooltip"));
        assert!(tip.contains(text), "{id}: {tip}");
        assert!(close(convert(id, base, 1.0), factor, 1e-9), "{id}");
    }
}
