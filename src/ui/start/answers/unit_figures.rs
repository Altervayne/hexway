//! Showing a number to six significant figures in the language's numbers:
//! plainly from a millionth up to a million billion, and as six figures times a
//! power of ten past that.

// -- Crate Imports --
use crate::locale::{Catalog, TemplateKey};

/// A number past the plain range: six figures times a power of ten.
const POWER: TemplateKey<2> = TemplateKey::new("answer.power", ["mantissa", "exponent"]);
/// The significant figures an answer shows.
const SIGNIFICANT: i32 = 6;

/// `value` to six significant figures in `catalog`'s numbers, as a power of
/// ten when it is too large or too small to show plainly.
pub(super) fn shown_number(value: f64, catalog: &Catalog) -> String {
    match significant(value) {
        Figures::Plain(text) => catalog.decimal_text(&text),
        Figures::Power { mantissa, exponent } => catalog.fill(
            POWER,
            [&catalog.decimal_text(&mantissa), &exponent.to_string()],
        ),
    }
}

/// A value to six significant figures.
#[derive(Debug, PartialEq)]
pub(super) enum Figures {
    Plain(String),
    Power { mantissa: String, exponent: i32 },
}

/// `value` to six significant figures, trailing zeros cut: plainly from a
/// millionth up to a million billion, as a mantissa and a power of ten past
/// that.
pub(super) fn significant(value: f64) -> Figures {
    if value == 0.0 {
        return Figures::Plain("0".to_owned());
    }
    let magnitude = value.abs().log10().floor() as i32;
    if (-6..15).contains(&magnitude) {
        let decimals = (SIGNIFICANT - 1 - magnitude).clamp(0, 12) as usize;
        return Figures::Plain(trimmed(format!("{value:.decimals$}")));
    }
    let mut exponent = magnitude;
    let mut mantissa = value / 10f64.powi(exponent);
    // Rounding may carry the mantissa to ten.
    if mantissa.abs() >= 9.999_995 {
        mantissa /= 10.0;
        exponent += 1;
    }
    let decimals = (SIGNIFICANT - 1) as usize;
    Figures::Power {
        mantissa: trimmed(format!("{mantissa:.decimals$}")),
        exponent,
    }
}

/// A decimal number's trailing zeros and point cut, and no negative zero.
fn trimmed(text: String) -> String {
    let cut = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        &text
    };
    match cut {
        "-0" => "0".to_owned(),
        cut => cut.to_owned(),
    }
}
