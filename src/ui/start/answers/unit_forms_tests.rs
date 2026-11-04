//! The units that convert by more than a factor: the temperature scales with
//! their offsets, the fuel economy's inverse, the gas mark's table and the
//! pixel's density.

use super::unit_table::{APPROXIMATE, Context, Conv, DEFAULT_DPI, HISTORICAL, Unit, units};

fn unit(id: &str) -> &'static Unit {
    units().iter().find(|unit| unit.id() == id).unwrap_or_else(|| panic!("no unit {id}"))
}

fn convert(from: &str, to: &str, value: f64) -> f64 {
    let base = unit(from).base_of(value, Context::default()).expect("a value");
    unit(to).value_of(base, Context::default()).expect("a value")
}

fn close(found: f64, expected: f64, relative: f64) -> bool {
    (found - expected).abs() <= relative * expected.abs().max(found.abs())
}

#[test]
fn the_affine_scales_return_to_their_value_at_the_temperatures_that_matter() {
    for unit in units().iter().filter(|unit| matches!(unit.conv(), Conv::Affine { .. })) {
        for value in [-273.0, 0.0, 25.0, 1000.0] {
            let base = unit.base_of(value, Context::default()).expect("a value");
            let back = unit.value_of(base, Context::default()).expect("a value");
            let scale = value.abs().max(300.0);
            assert!((back - value).abs() <= 1e-12 * scale, "{}: {value} came back as {back}", unit.id());
        }
    }
}

#[test]
fn the_historical_scales_freeze_and_boil_water_where_their_makers_put_it() {
    let freezing = 273.15;
    let boiling = 373.15;
    let scales = [
        ("reaumur", 0.0, 80.0),
        ("romer", 7.5, 60.0),
        ("newton_t", 0.0, 33.0),
        ("delisle", 150.0, 0.0),
        ("rankine", 491.67, 671.67),
        ("c", 0.0, 100.0),
        ("f", 32.0, 212.0),
    ];
    for (id, at_freezing, at_boiling) in scales {
        let low = unit(id).value_of(freezing, Context::default()).expect("a value");
        let high = unit(id).value_of(boiling, Context::default()).expect("a value");
        assert!(close(low, at_freezing, 1e-12) || (low - at_freezing).abs() < 1e-9, "{id}: {low}");
        assert!(close(high, at_boiling, 1e-12) || (high - at_boiling).abs() < 1e-9, "{id}: {high}");
    }
}

#[test]
fn the_wedgwood_scale_follows_its_own_calibration_and_is_flagged_historical() {
    let wedgwood = unit("wedgwood");
    assert!(wedgwood.has(HISTORICAL) && wedgwood.has(APPROXIMATE));
    // Zero at 1077 degF; one degree is 130 degF.
    let zero_in_fahrenheit = convert("wedgwood", "f", 0.0);
    assert!((zero_in_fahrenheit - 1077.0).abs() < 1e-9, "{zero_in_fahrenheit}");
    assert!((convert("wedgwood", "f", 1.0) - 1207.0).abs() < 1e-9);
    assert!(units().iter().all(|unit| unit.id() != "leiden"), "the Leiden scale is dropped");
}

#[test]
fn a_fuel_economy_is_an_inverse_that_refuses_what_is_not_positive() {
    assert!(close(convert("mpg_us", "l100", 30.0), 7.840_49, 1e-5));
    assert!(close(convert("l100", "mpg_us", 10.0), 23.521_5, 1e-5));
    assert!(close(convert("l100", "l100", 7.0), 7.0, 1e-12));
    assert!(close(convert("l100", "kml", 5.0), 20.0, 1e-12));
    let round_trip = convert("mpg_uk", "l100", convert("l100", "mpg_uk", 6.5));
    assert!(close(round_trip, 6.5, 1e-14), "{round_trip}");
    for id in ["l100", "kml", "mpg_us", "mpg_uk"] {
        for value in [0.0, -1.0, f64::NAN, -f64::INFINITY] {
            assert_eq!(unit(id).base_of(value, Context::default()), None, "{id} {value}");
        }
    }
    assert_eq!(unit("kml").value_of(0.0, Context::default()), None);
    assert_eq!(unit("l100").value_of(-1.0, Context::default()), None);
}

#[test]
fn the_gas_mark_is_a_table_read_both_ways() {
    let mark = unit("gas_mark");
    let context = Context::default();
    let rows = [
        (0.25, 110.0),
        (0.5, 120.0),
        (1.0, 140.0),
        (2.0, 150.0),
        (3.0, 170.0),
        (4.0, 180.0),
        (5.0, 190.0),
        (6.0, 200.0),
        (7.0, 220.0),
        (8.0, 230.0),
        (9.0, 240.0),
        (10.0, 260.0),
    ];
    for (key, celsius) in rows {
        let kelvin = mark.base_of(key, context).expect("a mark");
        assert!((kelvin - (celsius + 273.15)).abs() < 1e-9, "mark {key}");
        assert_eq!(mark.value_of(kelvin, context), Some(key));
        assert!(!mark.is_nearest(kelvin));
    }
    for value in [0.3, 11.0, -1.0, 0.0, f64::NAN] {
        assert_eq!(mark.base_of(value, context), None, "mark {value}");
    }
    // 115 C is as near 110 as 120: the lower mark.
    assert_eq!(mark.value_of(115.0 + 273.15, context), Some(0.25));
    assert!(mark.is_nearest(115.0 + 273.15));
    assert_eq!(mark.value_of(176.67 + 273.15, context), Some(4.0));
    assert_eq!(mark.value_of(300.0, context), None, "more than ten kelvin from every row");
    assert_eq!(mark.value_of(f64::NAN, context), None);
}

#[test]
fn a_pixel_is_a_length_that_depends_on_its_density() {
    let pixel = unit("px");
    let at = |dpi| Context { dpi };
    assert!(close(pixel.base_of(1.0, Context::default()).expect("a size"), 0.0254 / DEFAULT_DPI, 1e-15));
    assert!(close(pixel.base_of(1.0, at(144.0)).expect("a size"), 0.0254 / 144.0, 1e-15));
    assert!(close(convert("in", "px", 1.0), 96.0, 1e-12));
    assert!(close(convert("pt", "px", 1.0), 96.0 / 72.0, 1e-12));
    assert!(pixel.base_of(1.0, at(1.0)).is_some() && pixel.base_of(1.0, at(9600.0)).is_some());
    for dpi in [0.0, 0.5, 9600.5, 10_000.0, f64::NAN, -96.0] {
        assert_eq!(pixel.base_of(1.0, at(dpi)), None, "{dpi}");
        assert_eq!(pixel.value_of(1.0, at(dpi)), None, "{dpi}");
    }
    assert!(pixel.is_pixel() && !unit("pt").is_pixel());
}
