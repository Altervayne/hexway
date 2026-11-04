//! The names units are typed as: which names two units share, how a name
//! shared across kinds is settled by the other side of the query, and how
//! names fold (case, accents, the micro sign, apostrophes).

use std::collections::HashMap;

use super::answer;
use super::unit_names::normalized;
use super::unit_table::{Category, units};
use crate::locale::{Catalog, offered_languages};
use Category::{Angle, Area, Charge, Length, Power, Temperature, Volume};

fn english(query: &str) -> Option<String> {
    answer(query, Catalog::english()).map(|found| found.value.replace('\u{a0}', " "))
}

fn french(query: &str) -> Option<String> {
    let catalog = Catalog::bundled("fr").expect("bundled");
    answer(query, catalog).map(|found| found.value.replace('\u{a0}', " "))
}

/// Every name in `catalog` and English as it is compared, with the units that hold it: a name
/// written after = compares as written, any other folded.
fn holders(catalog: &Catalog) -> Vec<(String, Vec<usize>)> {
    let mut held: HashMap<String, Vec<usize>> = HashMap::new();
    for language in [catalog, Catalog::english()] {
        for (index, unit) in units().iter().enumerate() {
            let line = language.text(unit.line());
            let names = line.split_once('|').map_or("", |(_, names)| names);
            for name in names.split(',') {
                let name = match name.trim().strip_prefix('=') {
                    Some(exact) => format!("={exact}"),
                    None => normalized(name),
                };
                let units = held.entry(name).or_default();
                if !units.contains(&index) {
                    units.push(index);
                }
            }
        }
    }
    held.into_iter().collect()
}

#[test]
fn only_the_names_meant_to_be_shared_name_two_units() {
    // Two units of one kind that a name is meant to leave unanswered.
    let same_kind = [
        "fl oz",
        "fluid ounce",
        "fluid ounces",
        "pt",
        "pint",
        "pints",
        "gal",
        "gallon",
        "gallons",
        "ton",
        "tons",
        "once liquide",
        "onces liquides",
        "pinte",
        "pintes",
    ];
    // A name meant to be settled by the other side of the query, with the kinds it names.
    let across_kinds: [(&str, &[Category]); 14] = [
        ("rad", &[Angle, Category::AbsorbedDose]),
        ("pt", &[Length, Volume]),
        ("mil", &[Length, Angle]),
        ("c", &[Temperature, Charge]),
        ("football field", &[Length, Area]),
        ("football fields", &[Length, Area]),
        ("football pitch", &[Length, Area]),
        ("football pitches", &[Length, Area]),
        ("american football field", &[Length, Area]),
        ("american football fields", &[Length, Area]),
        ("fifa pitch", &[Length, Area]),
        ("fifa pitches", &[Length, Area]),
        ("soccer pitch", &[Length, Area]),
        ("soccer pitches", &[Length, Area]),
    ];
    let french_across_kinds: [(&str, &[Category]); 6] = [
        ("terrain de football americain", &[Length, Area]),
        ("terrains de football americain", &[Length, Area]),
        ("terrain de football", &[Length, Area]),
        ("terrains de football", &[Length, Area]),
        ("tr", &[Angle, Power]),
        ("terrain de foot", &[Length, Area]),
    ];
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for (name, held) in holders(catalog).into_iter().filter(|(_, held)| held.len() > 1) {
            let mut kinds: Vec<Category> = held.iter().map(|&unit| units()[unit].category()).collect();
            kinds.sort_unstable();
            let one_kind = kinds.windows(2).any(|pair| pair[0] == pair[1]);
            kinds.dedup();
            if one_kind {
                assert!(same_kind.contains(&name.as_str()), "{tag}: {name} names two units of one kind");
            }
            if kinds.len() > 1 {
                let meant = across_kinds.iter().chain(&french_across_kinds).find(|(meant, _)| *meant == name);
                let meant = meant.unwrap_or_else(|| panic!("{tag}: {name} names units of {kinds:?}"));
                let mut expected = meant.1.to_vec();
                expected.sort_unstable();
                assert_eq!(kinds, expected, "{tag}: {name}");
            }
        }
    }
}

#[test]
fn a_name_shared_across_kinds_is_settled_by_the_other_side_in_both_directions() {
    let table = [
        ("1 rad in deg", Some("57.2958 \u{b0}")),
        ("1 deg in rad", Some("0.0174533 rad")),
        ("1 rad in gy", Some("0.01 Gy")),
        ("1 gy in rad", Some("100 rad")),
        ("1 rad in rad", Some("1 rad")),
        ("1 rad in sv", None),
        ("1 mil in mm", Some("0.0254 mm")),
        ("1 mm in mil", Some("39.3701 mil")),
        ("1 mil in deg", Some("0.05625 \u{b0}")),
        ("1 deg in mil", Some("17.7778 mil")),
        ("5 c in mah", Some("1.38889 mAh")),
        ("18 mah in c", Some("64.8 C")),
        ("1 c in f", Some("33.8 \u{b0}F")),
        ("1 c in c", Some("1 \u{b0}C")),
        ("1 pt in ml", None),
        ("1 pt in pt", None),
        ("1 pt in cm", Some("0.0352778 cm")),
        ("1 cm in pt", Some("28.3465 pt")),
        ("1 us pt in ml", Some("473.176 ml")),
        ("1 football field in yd", Some("100 yd")),
        ("1 football field in m2", Some("5351.22 m\u{b2}")),
        ("1 football pitch in m", Some("105 m")),
        ("1 m2 in football pitches", Some("0.000140056 football pitch")),
        ("1 kN in N", Some("1000 N")),
        ("1 kn in km/h", Some("1.852 km/h")),
        ("1 TR in btu/h", Some("12000 BTU/h")),
    ];
    for (query, expected) in table {
        assert_eq!(english(query).as_deref(), expected, "{query}");
    }
    assert_eq!(french("1 TR en btu/h").as_deref(), Some("12000 BTU/h"));
    assert_eq!(french("1 tr en \u{b0}").as_deref(), Some("360 \u{b0}"));
    assert_eq!(french("1 TR en \u{b0}").as_deref(), Some("360 \u{b0}"));
}

#[test]
fn a_name_is_found_whatever_its_case_accents_micro_sign_or_apostrophe() {
    let table = [
        ("80 reaumur in c", "100 \u{b0}C"),
        ("80 R\u{e9}aumur in c", "100 \u{b0}C"),
        ("80 REAUMUR in c", "100 \u{b0}C"),
        ("60 romer in c", "100 \u{b0}C"),
        ("60 R\u{f8}mer in c", "100 \u{b0}C"),
        ("1 \u{b5}m in nm", "1000 nm"),
        ("1 \u{3bc}m in nm", "1000 nm"),
        ("1 um in nm", "1000 nm"),
        ("1 \u{b5}s in ns", "1000 ns"),
        ("1000 \u{3bc}l in ml", "1 ml"),
        ("1 \u{b5}g in mg", "0.001 mg"),
        ("1 \u{c5} in nm", "0.1 nm"),
        ("1 angstrom in nm", "0.1 nm"),
    ];
    for (query, expected) in table {
        assert_eq!(english(query).as_deref(), Some(expected), "{query}");
    }
    let table = [
        ("80 r\u{e9}aumur en c", "100 \u{b0}C"),
        ("80 reaumur en c", "100 \u{b0}C"),
        ("1 pouce d'eau en pa", "249,089 Pa"),
        ("1 pouce d\u{2019}eau en pa", "249,089 Pa"),
        ("1 ann\u{e9}e-lumi\u{e8}re en km", "9460730472581 km"),
        ("1 annee lumiere en km", "9460730472581 km"),
        ("1 \u{b5}m en nm", "1000 nm"),
    ];
    for (query, expected) in table {
        assert_eq!(french(query).as_deref(), Some(expected), "{query}");
    }
}

#[test]
fn an_exact_name_keeps_its_case_and_a_folded_name_does_not() {
    assert_eq!(english("1 kN in N").as_deref(), Some("1000 N"));
    assert_eq!(english("1 MeV in eV").as_deref(), Some("1000000 eV"));
    assert_eq!(english("1 EB in TB").as_deref(), Some("1000000 TB"));
    assert_eq!(english("1 EiB in GiB").as_deref(), Some("1073741824 GiB"));
    assert_eq!(english("1 ZiB in GiB"), None, "2^70 overflows a u64");
    assert_eq!(english("1 mw in w"), None, "mW and MW differ by case");
    assert_eq!(english("1 mW in W").as_deref(), Some("0.001 W"));
    assert_eq!(english("1 MW in kW").as_deref(), Some("1000 kW"));
    assert_eq!(english("1 mc in c"), None, "mC is exact");
    assert_eq!(english("1 mC in coulomb").as_deref(), Some("0.001 C"));
    assert_eq!(english("1 ghz in mhz").as_deref(), Some("1000 MHz"));
    assert_eq!(english("1 R_E in km").as_deref(), Some("6378.1 km"));
    assert_eq!(english("1 r_e in km"), None, "R_E is exact");
    assert_eq!(english("1 t_P in s").as_deref(), Some("5.39125 x 10^-44 s"));
    assert_eq!(english("1 T_P in k").as_deref(), Some("1.41678 x 10^32 K"));
    assert_eq!(english("1 t_p in s"), None, "t_P is exact: it differs from T_P by case only");
    assert_eq!(english("1 planck time in s").as_deref(), Some("5.39125 x 10^-44 s"));
    assert_eq!(english("1 planck in s"), None, "a bare Planck names nothing");
}

#[test]
fn names_the_spec_keeps_apart_stay_apart() {
    assert_eq!(english("1 nm in m").as_deref(), Some("1 x 10^-9 m"), "nm is the nanometre");
    assert_eq!(english("1 nmi in m").as_deref(), Some("1852 m"));
    assert_eq!(english("1 pc in m").as_deref(), Some("3.08568 x 10^16 m"), "pc is the parsec");
    assert_eq!(english("1 pica in m").as_deref(), Some("0.00423333 m"));
    assert_eq!(english("1 m in min"), None, "m is the metre only");
    assert_eq!(english("1 mo in d"), None, "mo is no month");
    assert_eq!(english("1 month in d").as_deref(), Some("30.4369 d"));
    assert_eq!(english("1 year in month").as_deref(), Some("12 mth"));
    assert_eq!(english("1 ly in au").as_deref(), Some("63241.1 au"));
    assert_eq!(english("1 pound in kg").as_deref(), Some("0.453592 kg"));
    assert_eq!(english("1 pound in N"), None, "a pound is a mass");
    assert_eq!(english("1 pound-force in N").as_deref(), Some("4.44822 N"));
    assert_eq!(english("1 newton in N").as_deref(), Some("1 N"));
    assert_eq!(english("1 N in degN"), None, "a force is not a temperature");
    assert_eq!(english("100 degN in degC").as_deref(), Some("303.03 \u{b0}C"));
    assert_eq!(english("1 mpg in mpg uk").as_deref(), Some("1.20095 mpg (UK)"));
    assert_eq!(english("1 decade in year").as_deref(), Some("10 yr"));
    assert_eq!(english("10 dec in year"), None, "dec is no decade");
    assert_eq!(english("1 kt in m/s").as_deref(), Some("0.514444 m/s"), "kt is the knot");
    assert_eq!(english("1 ch in m"), None);
}
