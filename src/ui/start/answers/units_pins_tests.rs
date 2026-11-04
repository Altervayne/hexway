//! The answers units gave before the table grew, pinned word for word, and
//! the answers the new units give: every query a person is known to type.

use super::answer;
use crate::locale::Catalog;

fn english(query: &str) -> Option<String> {
    answer(query, Catalog::english()).map(|found| found.value.replace('\u{a0}', " "))
}

fn french(query: &str) -> Option<String> {
    let catalog = Catalog::bundled("fr").expect("bundled");
    answer(query, catalog).map(|found| found.value.replace('\u{a0}', " "))
}

fn echo(query: &str, tag: &str) -> Option<String> {
    let catalog = Catalog::bundled(tag).expect("bundled");
    answer(query, catalog).map(|found| found.echo)
}

#[test]
fn the_answers_units_always_gave_are_unchanged() {
    let table = [
        ("10 km in mi", "6.21371 mi"),
        ("1 mi to km", "1.60934 km"),
        ("72 f to c", "22.2222 \u{b0}C"),
        ("-40 c to f", "-40 \u{b0}F"),
        ("0 c in k", "273.15 K"),
        ("5 kg -> lb", "11.0231 lb"),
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
        ("500 Mb in MB", "62.5 MB"),
        ("1 Gb in GB", "0.125 GB"),
        ("8 b in bit", "8 bit"),
        ("1 B in bit", "8 bit"),
        ("1 kb in bit", "1000 bit"),
        ("1 KB in kb", "8 kbit"),
        ("100 Cal in kJ", "418.4 kJ"),
        ("1000 cal in kcal", "1 kcal"),
        ("1 megabyte in KILOBYTES", "1000 kB"),
        ("1 us gallon in l", "3.78541 l"),
        ("1 in in in", "1 in"),
        ("1 cup in tsp", "48 tsp"),
        ("1 c in c", "1 \u{b0}C"),
        ("1 C in C", "1 \u{b0}C"),
        ("1 C in F", "33.8 \u{b0}F"),
        ("3 knots in km/h", "5.556 km/h"),
        ("1 TB in GiB", "931.323 GiB"),
    ];
    for (query, expected) in table {
        assert_eq!(english(query).as_deref(), Some(expected), "{query}");
    }
    let still_nothing = [
        "1 gallon in l",
        "2 pints to ml",
        "1 ton in kg",
        "1 pint in ml",
        "2 ton in kg",
        "10 km in kg",
        "10 in",
        "km in mi",
        "1,5 km in mi",
        "1 mb in kb",
        "1 gb in mb",
        "100 CAL in kJ",
        "1 m in s",
    ];
    for query in still_nothing {
        assert_eq!(english(query), None, "{query}");
    }
    assert_eq!(french("1 gallon en l"), None);
}

#[test]
fn the_answers_french_always_gave_are_unchanged() {
    assert_eq!(french("1,5 Go en Mo").as_deref(), Some("1500 Mo"));
    assert_eq!(french("10 km en mi").as_deref(), Some("6,21371 mi"));
    assert_eq!(french("72 \u{b0}F en \u{b0}C").as_deref(), Some("22,2222 \u{b0}C"));
    assert_eq!(french("2 jours en heures").as_deref(), Some("48 h"));
    assert_eq!(french("1 To vers Go").as_deref(), Some("1000 Go"));
    assert_eq!(french("1.5 kg en livres").as_deref(), Some("3,30693 lb"));
    assert_eq!(french("1 go en mo").as_deref(), Some("1000 Mo"));
    assert_eq!(
        french("99999999999999999999 km en mi").as_deref(),
        Some("6,21371 x 10^19 mi")
    );
    assert_eq!(
        echo("1,5 Go en Gio", "fr").as_deref(),
        Some("1,5 Go en Gio (unit\u{e9}s d\u{e9}cimales et binaires) =")
    );
    assert_eq!(
        echo("100000000000000000000 km in mi", "en").as_deref(),
        Some("1 x 10^20 km in mi =")
    );
    assert_eq!(echo("5 km = m", "en").as_deref(), Some("5 km in m ="));
}

#[test]
fn the_new_units_answer_with_the_figures_their_factors_give() {
    let table = [
        ("7 football fields in AU", "4.27867 x 10^-9 au"),
        ("1 football field in yd", "100 yd"),
        ("1 football field in acre", "1.32231 ac"),
        ("1 ly in m", "9.46073 x 10^15 m"),
        ("1 pc in ly", "3.26156 ly"),
        ("1 au in km", "149597871 km"),
        ("100 c to f", "212 \u{b0}F"),
        ("0 c in rankine", "491.67 \u{b0}R"),
        ("-273.15 c in k", "0 K"),
        ("32 f in c", "0 \u{b0}C"),
        ("30 mpg in l/100km", "7.84049 L/100 km"),
        ("10 l/100km in mpg", "23.5215 mpg"),
        ("1 mach in m/s", "340.294 m/s"),
        ("12 pt in px", "16 px"),
        ("1 pt in px", "1.33333 px"),
        ("1 in in px", "96 px"),
        ("1 pica in pt", "12 pt"),
        ("12 pt in cm", "0.423333 cm"),
        ("1 rad in deg", "57.2958 \u{b0}"),
        ("1 rad in gy", "0.01 Gy"),
        ("1 rad in rad", "1 rad"),
        ("5 c in mah", "1.38889 mAh"),
        ("1 mil in mm", "0.0254 mm"),
        ("1 mil in deg", "0.05625 \u{b0}"),
        ("1 hp in W", "745.7 W"),
        ("1 banana in uSv", "0.1 \u{b5}Sv"),
        ("5 lbf in N", "22.2411 N"),
        ("1 kN in N", "1000 N"),
        ("5 kn in km/h", "9.26 km/h"),
    ];
    for (query, expected) in table {
        assert_eq!(english(query).as_deref(), Some(expected), "{query}");
    }
    for query in ["1 pt in ml", "1 pt in pt", "1 rad in sv", "10 km in parsecs blorps"] {
        assert_eq!(english(query), None, "{query}");
    }
}

#[test]
fn the_gas_mark_is_a_table_and_a_temperature_off_it_is_the_nearest_mark() {
    assert_eq!(english("gas mark 4 in c").as_deref(), Some("180 \u{b0}C"));
    assert_eq!(english("4 gas mark in c").as_deref(), Some("180 \u{b0}C"));
    assert_eq!(english("gas mark 1/4 in c").as_deref(), Some("110 \u{b0}C"));
    assert_eq!(english("gas mark 0.5 in c").as_deref(), Some("120 \u{b0}C"));
    assert_eq!(english("350 f in gas mark").as_deref(), Some("gas mark 4"));
    assert_eq!(english("115 c in gas mark").as_deref(), Some("gas mark 1/4"));
    assert_eq!(english("120 c in gas mark").as_deref(), Some("gas mark 1/2"));
    assert_eq!(english("gas mark 4 in gas mark").as_deref(), Some("gas mark 4"));
    assert_eq!(english("gas mark 11 in c"), None);
    assert_eq!(english("gas mark 0.3 in c"), None);
    assert_eq!(english("gas mark -1 in c"), None);
    assert_eq!(english("500 c in gas mark"), None, "too far from every mark");
    assert_eq!(english("1 c in gas mark"), None);
    assert_eq!(echo("350 f in gas mark", "en").as_deref(), Some("350 f in gas mark (nearest mark) ="));
    assert_eq!(echo("180 c in gas mark", "en").as_deref(), Some("180 c in gas mark ="));
    assert_eq!(echo("gas mark 4 in c", "en").as_deref(), Some("gas mark 4 in c ="));
    assert_eq!(french("thermostat 6 en c").as_deref(), Some("200 \u{b0}C"));
    assert_eq!(french("200 c en thermostat").as_deref(), Some("thermostat 6"));
}

#[test]
fn a_fuel_economy_converts_through_an_inverse_and_refuses_what_is_not_positive() {
    for query in ["0 l/100km in mpg", "-5 mpg in l/100km", "0 mpg in km/l", "0 km/l in l/100km"] {
        assert_eq!(english(query), None, "{query}");
    }
    assert_eq!(english("20 km/l in l/100km").as_deref(), Some("5 L/100 km"));
    assert_eq!(english("10 km/l in l/100km").as_deref(), Some("10 L/100 km"));
    assert_eq!(english("30 mpg uk in mpg").as_deref(), Some("24.9802 mpg"));
    assert_eq!(french("30 mpg en l/100km").as_deref(), Some("7,84049 l/100 km"));
}

#[test]
fn a_pixel_is_read_at_96_dpi_unless_the_query_says_otherwise() {
    assert_eq!(english("12 pt in px at 144 dpi").as_deref(), Some("24 px"));
    assert_eq!(english("12 pt in px @ 144 dpi").as_deref(), Some("24 px"));
    assert_eq!(english("12 pt in px 144 dpi").as_deref(), Some("24 px"));
    assert_eq!(english("12 pt in px 144 ppi").as_deref(), Some("24 px"));
    assert_eq!(english("1 in in px at 300 dpi").as_deref(), Some("300 px"));
    assert_eq!(english("12 pt in px at 0 dpi"), None);
    assert_eq!(english("12 pt in px at 10000 dpi"), None);
    assert_eq!(english("12 pt in cm at 144 dpi"), None, "a density needs a pixel");
    assert_eq!(echo("12 pt in px", "en").as_deref(), Some("12 pt in px (96 dpi) ="));
    assert_eq!(
        echo("12 pt in px at 144 dpi", "en").as_deref(),
        Some("12 pt in px (144 dpi) =")
    );
    assert_eq!(french("12 pt en px \u{e0} 144 ppp").as_deref(), Some("24 px"));
    assert_eq!(echo("12 pt en px", "fr").as_deref(), Some("12 pt en px (96 ppp) ="));
}

#[test]
fn a_brand_unit_answers_in_its_food_energy() {
    assert_eq!(english("1 big mac in kcal").as_deref(), Some("540 kcal"));
    assert_eq!(english("2 big macs in kcal").as_deref(), Some("1080 kcal"));
    assert_eq!(english("1 whopper in kcal").as_deref(), Some("670 kcal"));
    assert_eq!(english("1000 kcal in whoppers").as_deref(), Some("1.49254 Whopper (2010)"));
    assert_eq!(french("1 big mac en kcal").as_deref(), Some("540 kcal"));
}

#[test]
fn french_writes_the_comma_in_new_answers_too() {
    assert_eq!(french("1 ly en m").as_deref(), Some("9,46073 x 10^15 m"));
    assert_eq!(french("1 pc en ly").as_deref(), Some("3,26156 al"));
    assert_eq!(french("1 ann\u{e9}e-lumi\u{e8}re en km").as_deref(), Some("9460730472581 km"));
    assert_eq!(french("1,5 pouces en cm").as_deref(), Some("3,81 cm"));
    assert_eq!(french("0,5 mach en m/s").as_deref(), Some("170,147 m/s"));
    assert_eq!(english("1.5 inches in cm").as_deref(), Some("3.81 cm"));
}

#[test]
fn the_extreme_ranges_show_as_powers_of_ten() {
    let table = [
        ("1 Gpc in planck length", "1.90915 x 10^60 l_P"),
        ("1 mpc in planck length", "1.90915 x 10^57 l_P"),
        ("1 planck length in Mpc", "5.23793 x 10^-58 Mpc"),
        ("1 planck time in s", "5.39125 x 10^-44 s"),
        ("1 foe in planck energy", "5.11226 x 10^34 E_P"),
    ];
    for (query, expected) in table {
        assert_eq!(english(query).as_deref(), Some(expected), "{query}");
    }
    let hundred_digits = format!("1{} pc in m", "0".repeat(100));
    assert_eq!(english(&hundred_digits).as_deref(), Some("3.08568 x 10^116 m"));
    let past_the_cap = format!("1{} pc in m", "0".repeat(130));
    assert_eq!(english(&past_the_cap), None, "a query past 128 characters is not read");
}

#[test]
fn the_rounding_of_an_offset_scale_is_zero_and_no_other_result_is() {
    assert_eq!(english("300 k in planck temperature").as_deref(), Some("2.11747 x 10^-30 T_P"));
    assert_eq!(english("0.0000001 c in c").as_deref(), Some("1 x 10^-7 \u{b0}C"));
    assert_eq!(english("0.000001 c in k").as_deref(), Some("273.15 K"));
    assert_eq!(english("-273.15 c in k").as_deref(), Some("0 K"));
    assert_eq!(english("-459.67 f in c").as_deref(), Some("-273.15 \u{b0}C"));
}

#[test]
fn a_gas_mark_at_the_edge_of_ten_kelvin_is_read() {
    assert_eq!(english("518 f in gas mark").as_deref(), Some("gas mark 10"));
    assert_eq!(english("100 c in gas mark").as_deref(), Some("gas mark 1/4"));
    assert_eq!(english("519 f in gas mark"), None);
}
