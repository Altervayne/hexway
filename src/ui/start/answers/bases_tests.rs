//! Whole numbers between binary, octal, decimal and hexadecimal: the words
//! that name a base, the prefixes, the 64-bit limit, the grouping, the minus
//! sign of a decimal number, and what gives no answer.

use super::answer;
use super::bases::conversion;
use super::converter_core::Prefill;
use crate::locale::Catalog;

fn english(query: &str) -> Option<String> {
    answer(query, Catalog::english()).map(|found| found.value)
}

fn french(query: &str) -> Option<String> {
    let catalog = Catalog::bundled("fr").expect("bundled");
    answer(query, catalog).map(|found| found.value)
}

#[test]
fn a_number_is_written_in_the_base_asked_for() {
    let table = [
        ("255 in hex", "FF"),
        ("255 to hex", "FF"),
        ("255 -> hex", "FF"),
        ("255 = hex", "FF"),
        ("0xff to bin", "11111111"),
        ("0b1010 to dec", "10"),
        ("0o17 to dec", "15"),
        ("255 dec to oct", "377"),
        ("1010 bin to dec", "10"),
        ("ff hex to dec", "255"),
        ("FF hexadecimal to decimal", "255"),
        ("255 in binary", "11111111"),
        ("255 in octal", "377"),
        ("0 in hex", "0"),
        ("1010 in bin", "1111110010"),
    ];
    for (query, expected) in table {
        assert_eq!(english(query).as_deref(), Some(expected), "{query}");
    }
}

#[test]
fn the_largest_64_bit_number_converts_and_one_more_does_not() {
    assert_eq!(
        english("18446744073709551615 in hex").as_deref(),
        Some("FFFFFFFFFFFFFFFF")
    );
    assert_eq!(
        english("FFFFFFFFFFFFFFFF hex to dec").as_deref(),
        Some("18446744073709551615")
    );
    assert_eq!(english("18446744073709551616 in hex"), None);
    assert_eq!(english("10000000000000000 hex to dec"), None);
    assert_eq!(english("99999999999999999999999 in bin"), None);
}

#[test]
fn a_decimal_with_a_minus_sign_is_written_in_64_bit_two_s_complement() {
    let table = [
        ("-1 in hex", "FFFFFFFFFFFFFFFF"),
        ("-10 in hex", "FFFFFFFFFFFFFFF6"),
        ("-10 to bin", "1111111111111111111111111111111111111111111111111111111111110110"),
        ("-10 in oct", "1777777777777777777766"),
        ("-10 in dec", "-10"),
        ("-10 dec to hex", "FFFFFFFFFFFFFFF6"),
        ("-9223372036854775808 in hex", "8000000000000000"),
        ("-9,223,372,036,854,775,808 in hex", "8000000000000000"),
        ("- 1_0 in hex", "FFFFFFFFFFFFFFF6"),
        ("-0 in hex", "0"),
        ("-128 -> hex", "FFFFFFFFFFFFFF80"),
    ];
    for (query, expected) in table {
        assert_eq!(english(query).as_deref(), Some(expected), "{query}");
    }
    assert_eq!(french("-10 en hex").as_deref(), Some("FFFFFFFFFFFFFFF6"));
    let found = answer("-10 in hex", Catalog::english()).expect("an answer");
    assert_eq!(found.echo, "-10 in hex =");
    assert_eq!(found.open_with, Some(Prefill::NegativeBases { value: -10 }));
    let found = answer("-10 in dec", Catalog::english()).expect("an answer");
    assert_eq!(found.open_with, Some(Prefill::NegativeBases { value: -10 }));
}

#[test]
fn a_minus_sign_on_another_base_or_past_64_bits_gives_no_answer() {
    for query in [
        "-ff hex to dec",
        "-0xff to dec",
        "-0b101 to dec",
        "-101 bin to dec",
        "-17 oct to dec",
        "-9223372036854775809 in hex",
        "-18446744073709551615 in hex",
        "-",
        "- in hex",
        "--1 in hex",
        "1-1 in hex",
        "-1,00 in hex",
    ] {
        assert_eq!(english(query), None, "{query}");
    }
}

#[test]
fn only_a_non_negative_integer_with_digits_of_its_base_converts_without_a_sign() {
    let nothing = [
        "1.5 in hex",
        "1e3 in hex",
        "ff in bin",
        "g hex in dec",
        "2 bin in dec",
        "9 oct in dec",
        "0x in dec",
        "0xzz in dec",
        "0b102 to dec",
        "255 in hexa",
        "255 in km",
        "10 km in hex",
    ];
    for query in nothing {
        assert_eq!(english(query), None, "{query}");
    }
    assert_eq!(french("1,5 en hex"), None, "a comma is a decimal point in French");
    for query in ["1,5 in hex", "1,0000 in hex", ",100 in hex", "1,00,000 in hex", "0b101 hex to dec", "0xff bin to dec", "0b1 oct to dec"] {
        assert_eq!(english(query), None, "{query}");
    }
    assert_eq!(english("0xff hex to dec").as_deref(), Some("255"));
    assert_eq!(english("1,000,000 in hex").as_deref(), Some("F4240"));
}

#[test]
fn spaces_underscores_and_the_thousands_mark_group_the_input_only() {
    assert_eq!(english("1,000 in hex").as_deref(), Some("3E8"));
    assert_eq!(english("1_000 in hex").as_deref(), Some("3E8"));
    assert_eq!(english("1 000 in hex").as_deref(), Some("3E8"));
    assert_eq!(english("1\u{a0}000 in hex").as_deref(), Some("3E8"));
    assert_eq!(french("1\u{a0}000 en hex").as_deref(), Some("3E8"));
    assert_eq!(english("65535 in bin").as_deref(), Some("1111111111111111"));
}

#[test]
fn every_base_converts_to_every_other() {
    let bases = [(2, "bin"), (8, "oct"), (10, "dec"), (16, "hex")];
    let written = |value: u64, base: u32| match base {
        2 => format!("{value:b}"),
        8 => format!("{value:o}"),
        16 => format!("{value:X}"),
        _ => value.to_string(),
    };
    for value in [0_u64, 1, 255, 65_535, 1_000_003, u64::MAX] {
        for (from, from_word) in bases {
            for (to, to_word) in bases {
                let query = format!("{} {from_word} to {to_word}", written(value, from));
                let expected = written(value, to);
                assert_eq!(english(&query).as_deref(), Some(expected.as_str()), "{query}");
            }
        }
    }
}

#[test]
fn french_names_the_bases_and_the_echo_repeats_the_query() {
    assert_eq!(french("255 en hexad\u{e9}cimal").as_deref(), Some("FF"));
    assert_eq!(french("255 en hexadecimal").as_deref(), Some("FF"));
    assert_eq!(french("ff hexad\u{e9}cimal vers d\u{e9}cimal").as_deref(), Some("255"));
    assert_eq!(french("255 vers binaire").as_deref(), Some("11111111"));
    assert_eq!(french("255 in hex").as_deref(), Some("FF"), "English joins and names too");
    let found = answer("ff hex to dec", Catalog::english()).expect("an answer");
    assert_eq!(found.echo, "ff hex to dec =");
    let found = answer("255 = hex", Catalog::english()).expect("an answer");
    assert_eq!(found.echo, "255 in hex =", "an equals sign never echoes twice");
}

#[test]
fn a_colour_is_not_a_number_in_a_base() {
    assert!(conversion("#ff0000 in hex", Catalog::english()).is_none());
    assert!(conversion("rgb(255, 0, 0) in hex", Catalog::english()).is_none());
}
