//! Unit conversions as a person types them, in English and in French: the
//! values, the names in both languages, the decimal comma, what a data answer
//! says of its units, and the questions that get no answer.

use super::answer;
use super::unit_table::UNITS;
use super::units::{Figures, normalized, significant};
use crate::locale::{Catalog, offered_languages};

fn english(query: &str) -> Option<String> {
    answer(query, Catalog::english()).map(|found| found.value.replace('\u{a0}', " "))
}

fn french(query: &str) -> Option<String> {
    let catalog = Catalog::bundled("fr").expect("bundled");
    answer(query, catalog).map(|found| found.value.replace('\u{a0}', " "))
}

#[test]
fn a_table_of_conversions_comes_out_right() {
    let table = [
        ("10 km in mi", "6.21371 mi"),
        ("1 mi to km", "1.60934 km"),
        ("72 f to c", "22.2222 \u{b0}C"),
        ("-40 c to f", "-40 \u{b0}F"),
        ("0 c in k", "273.15 K"),
        ("5 kg -> lb", "11.0231 lb"),
        ("5 kg \u{2192} lb", "11.0231 lb"),
        ("100 kmh in mph", "62.1371 mph"),
        ("12 in in cm", "30.48 cm"),
        ("1 acre in m2", "4046.86 m\u{b2}"),
        ("2 l in us gal", "0.528344 US gal"),
        ("90 min in h", "1.5 h"),
        ("1 GB in MB", "1000 MB"),
        ("1 gib in mib", "1024 MiB"),
        ("1 kwh in kcal", "860.421 kcal"),
        ("1 atm in hpa", "1013.25 hPa"),
        ("180 deg in rad", "3.14159 rad"),
        ("1 turn in deg", "360 \u{b0}"),
        ("1,000 m in km", "1 km"),
        ("3 kilometres to meters", "3000 m"),
    ];
    for (query, expected) in table {
        assert_eq!(english(query).as_deref(), Some(expected), "{query}");
    }
}

#[test]
fn french_reads_its_names_and_its_decimal_comma() {
    assert_eq!(french("1,5 Go en Mo").as_deref(), Some("1500 Mo"));
    assert_eq!(french("10 km en mi").as_deref(), Some("6,21371 mi"));
    assert_eq!(
        french("72 \u{b0}F en \u{b0}C").as_deref(),
        Some("22,2222 \u{b0}C")
    );
    assert_eq!(
        french("3 kilom\u{e8}tres en m\u{e8}tres").as_deref(),
        Some("3000 m")
    );
    assert_eq!(french("2 jours en heures").as_deref(), Some("48 h"));
    assert_eq!(french("1 To vers Go").as_deref(), Some("1000 Go"));
    assert_eq!(
        french("10 km in mi").as_deref(),
        Some("6,21371 mi"),
        "English joins too"
    );
    assert_eq!(french("1.5 kg en livres").as_deref(), Some("3,30693 lb"));
    let catalog = Catalog::bundled("fr").expect("bundled");
    let found = answer("1,5 Go en Gio", catalog).expect("an answer");
    assert_eq!(
        found.echo,
        "1,5 Go en Gio (unit\u{e9}s d\u{e9}cimales et binaires) ="
    );
}

#[test]
fn a_data_answer_says_what_its_units_are_and_others_do_not() {
    let catalog = Catalog::english();
    let decimal = answer("1 GB in MB", catalog).expect("an answer");
    assert_eq!(decimal.echo, "1 GB in MB (decimal units) =");
    let binary = answer("1 gib in mib", catalog).expect("an answer");
    assert_eq!(binary.echo, "1 gib in mib (binary units) =");
    let length = answer("10 KILOMETRES in mi", catalog).expect("an answer");
    assert_eq!(length.echo, "10 KILOMETRES in mi =", "the units as typed");
    let huge = answer("100000000000000000000 km in mi", catalog).expect("an answer");
    assert_eq!(huge.echo, "1 x 10^20 km in mi =", "a power of ten, as the answer shows");
    let equals = answer("5 km = m", catalog).expect("an answer");
    assert_eq!(equals.echo, "5 km in m =", "an equals sign never echoes twice");
}

#[test]
fn a_shared_name_a_mismatch_or_an_unknown_unit_gives_no_answer() {
    for query in [
        "1 gallon in l",
        "2 pints to ml",
        "1 ton in kg",
        "10 km in kg",
        "10 km in parsecs",
        "10 in",
        "km in mi",
        "1,5 km in mi",
    ] {
        assert_eq!(english(query), None, "{query}");
    }
    assert_eq!(french("1 gallon en l"), None);
    assert_eq!(english("1 us gallon in l").as_deref(), Some("3.78541 l"));
}

#[test]
fn every_unit_has_its_symbol_and_names_in_every_language() {
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for unit in &UNITS {
            let line = catalog.text(unit.line());
            let (symbol, names) = line.split_once('|').expect("a symbol and names");
            assert!(!symbol.trim().is_empty(), "{tag}: {line}");
            assert!(
                names.split(',').all(|name| !name.trim().is_empty()),
                "{tag}: {line}"
            );
        }
    }
}

#[test]
fn only_the_names_meant_to_be_shared_name_two_units() {
    let meant = [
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
    // A name written after = compares as written; any other folded.
    let compared = |name: &str| match name.trim().strip_prefix('=') {
        Some(exact) => format!("={exact}"),
        None => normalized(name),
    };
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let mut seen: Vec<(String, usize)> = Vec::new();
        for language in [catalog, Catalog::english()] {
            for (index, unit) in UNITS.iter().enumerate() {
                let line = language.text(unit.line());
                let names = line.split_once('|').map_or("", |(_, names)| names);
                for name in names.split(',').map(compared) {
                    let other = seen.iter().find(|(held, at)| *held == name && *at != index);
                    if let Some((held, _)) = other {
                        assert!(
                            meant.contains(&held.as_str()),
                            "{tag}: {held} names two units"
                        );
                    }
                    seen.push((name, index));
                }
            }
        }
    }
}

#[test]
fn an_abbreviation_whose_case_carries_meaning_matches_only_as_written() {
    let table = [
        ("500 Mb in MB", Some("62.5 MB")),
        ("1 Gb in GB", Some("0.125 GB")),
        ("8 b in bit", Some("8 bit")),
        ("1 B in bit", Some("8 bit")),
        ("1 kb in bit", Some("1000 bit")),
        ("1 KB in kb", Some("8 kbit")),
        ("100 Cal in kJ", Some("418.4 kJ")),
        ("1000 cal in kcal", Some("1 kcal")),
        ("1 mb in kb", None),
        ("1 gb in mb", None),
        ("100 CAL in kJ", None),
        ("1 megabyte in KILOBYTES", Some("1000 kB")),
    ];
    for (query, expected) in table {
        assert_eq!(english(query).as_deref(), expected, "{query}");
    }
    assert_eq!(french("1 go en mo").as_deref(), Some("1000 Mo"), "octets keep no case");
}

#[test]
fn the_french_echo_keeps_the_points_of_unit_names() {
    let catalog = Catalog::bundled("fr").expect("bundled");
    let spoon = answer("1.5 c. \u{e0} c. en ml", catalog).expect("an answer");
    assert_eq!(spoon.echo, "1,5 c. \u{e0} c. en ml =");
    let week = answer("1 sem. en jours", catalog).expect("an answer");
    assert_eq!(week.echo, "1 sem. en jours =");
    let cups = answer("2 tasses en ml", catalog).expect("an answer");
    assert_eq!(cups.echo, "2 tasses en ml =", "the plural as typed");
}

#[test]
fn results_round_to_six_significant_figures() {
    let plain = |text: &str| Figures::Plain(text.to_owned());
    let power = |mantissa: &str, exponent| Figures::Power {
        mantissa: mantissa.to_owned(),
        exponent,
    };
    assert_eq!(significant(6.213_711_922), plain("6.21371"));
    assert_eq!(significant(1500.0), plain("1500"));
    assert_eq!(significant(0.000_621_371_19), plain("0.000621371"));
    assert_eq!(significant(-0.000_000_01), power("-1", -8));
    assert_eq!(significant(6.213_711_9e19), power("6.21371", 19));
    assert_eq!(significant(9.999_999e20), power("1", 21), "a carried mantissa");
    assert_eq!(significant(0.0), plain("0"));
    assert_eq!(
        french("99999999999999999999 km en mi").as_deref(),
        Some("6,21371 x 10^19 mi")
    );
}

#[test]
fn hostile_queries_answer_or_decline_without_doubling_the_equals_sign() {
    let english_queries = [
        "1e3 m in km", "5 m", "pi m in cm", "1,5 km in m", "1.5.2 km in m",
        "0.0000000001 mm in km", "123456789 km in mi", "999999.6 m in m",
        "-0.0000001 c in k", "10 in in cm", "1 in in in", "1 km to mi to km", "1 m in s",
        "2 ton in kg", "1 pint in ml", "3 knots in km/h", "1 mph to kn", "1 cup in tsp",
        "1 TB in GiB", "1 GiB in GB", "1 day in wk", "1 in2 in cm2", "1 m2 in sq ft",
        "1 sq m in ft\u{b2}", "1 \u{b0}C in \u{b0}F",
    ];
    let french_queries = [
        "1 oz liq. us en ml", "1 To en Go", "1 Go to Mo", "1 KILOMETRE EN METRE",
        "1 noeud en km/h", "1 jour en h", "1\u{a0}000 m en km", "1.000,5 m en km",
        "2 tasses en ml", "1 tour en \u{b0}", "100 Mo en Mio",
    ];
    let french_catalog = Catalog::bundled("fr").expect("bundled");
    let checks = english_queries
        .iter()
        .map(|query| (*query, Catalog::english()))
        .chain(french_queries.iter().map(|query| (*query, french_catalog)));
    for (query, catalog) in checks {
        if let Some(found) = answer(query, catalog) {
            assert_eq!(found.echo.matches('=').count(), 1, "{query}: {}", found.echo);
            let number = found.value.split('\u{a0}').next().unwrap_or_default();
            assert!(!number.contains('e'), "{query}: {}", found.value);
        }
    }
    assert_eq!(english("1 m in s"), None, "different kinds never answer");
    assert_eq!(english("2 ton in kg"), None, "a shared name never answers");
    assert_eq!(english("1 in in in").as_deref(), Some("1 in"));
}
