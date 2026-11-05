//! The unit core's number reading and writing: the number or gas mark a
//! field holds as `catalog`'s language reads it, a value's own text and a
//! result with its unit as an answer writes it. `converter_core` hands these
//! out beside the rest of the core.

// -- Crate Imports --
use super::converter_core::UnitRef;
use super::number_reading::{Parser, read_number_prefix, whole_number_value};
use super::unit_figures::shown_number;
use super::unit_table::Unit;
use crate::locale::Catalog;

/// The number at the start of `text`, perhaps negative, as `catalog`'s
/// language reads numbers, and the text after it.
pub(in crate::ui) fn read_number<'a>(text: &'a str, catalog: &Catalog) -> Option<(f64, &'a str)> {
    read_number_prefix(text, catalog.decimal() == ',')
}

/// `unit`'s symbol in `catalog`.
pub(in crate::ui::start::answers) fn symbol_of<'a>(unit: &Unit, catalog: &'a Catalog) -> &'a str {
    catalog.text(unit.line()).split('|').next().unwrap_or_default().trim()
}

/// A gas mark as ovens print it: a quarter, a half or a whole number.
fn mark_text(mark: f64, catalog: &Catalog) -> String {
    match mark {
        0.25 => "1/4".to_owned(),
        0.5 => "1/2".to_owned(),
        mark => shown_number(mark, catalog),
    }
}

/// The gas mark `text` holds: the quarter or the half ovens print, or a
/// number in `catalog`'s language.
pub(in crate::ui) fn read_mark(text: &str, catalog: &Catalog) -> Option<f64> {
    match text.trim() {
        "1/4" => Some(0.25),
        "1/2" => Some(0.5),
        number => whole_number_value(number, catalog.decimal() == ',', |parser: &mut Parser<'_>| parser.number()),
    }
}

/// `value` of `unit` as its number alone: a gas mark's mark, any other
/// unit's six figures.
pub(in crate::ui) fn value_text(value: f64, unit: UnitRef, catalog: &Catalog) -> String {
    match unit.is_table() {
        true => mark_text(value, catalog),
        false => shown_number(value, catalog),
    }
}

/// `result` of `to` as an answer writes it: the number, a no-break space and
/// the symbol; a gas mark's symbol first, then its mark.
pub(in crate::ui::start::answers) fn result_in(result: f64, to: &Unit, catalog: &Catalog) -> String {
    let symbol = symbol_of(to, catalog);
    if to.is_table() {
        format!("{symbol}\u{a0}{}", mark_text(result, catalog))
    } else {
        format!("{}\u{a0}{symbol}", shown_number(result, catalog))
    }
}

/// `result` of `to` as Start's answer writes it.
pub(in crate::ui) fn result_text(result: f64, to: UnitRef, catalog: &Catalog) -> String {
    result_in(result, to.unit(), catalog)
}
