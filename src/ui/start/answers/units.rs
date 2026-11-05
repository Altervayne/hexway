//! Converting between units, offline: `10 km in mi`, `72 f to c`,
//! `1,5 Go en Mo`, `5 kg -> lb`, `gas mark 4 in c`, `12 pt in px at 144 dpi`.
//! A number, a unit, a word or arrow that joins them, and the unit wanted; the
//! units are found by the names the catalog gives them in the active language
//! and in English (in `unit_names`). A name two units of one kind share gives
//! no answer, and neither do units of different kinds, a value a unit does not
//! have (a fuel economy of zero, a gas mark off the table) or an abbreviation
//! whose case says nothing: an answer is never a guess. The result shows to
//! six significant figures in the language's numbers, a power of ten past the
//! plain range, beside the unit as the language writes it; the echo repeats
//! the query, its number in the language's way, and says what a data answer's
//! units are, which density a pixel was read at, and when a gas mark is only
//! the nearest to a temperature.

// -- Crate Imports --
use super::converter_core::{CategoryRef, Prefill, UnitRef, converted, result_in};
use super::joins::{equals_word, places, words};
use super::unit_names::{Resolved, index, normalized, spaced};
use super::unit_table::{Category, Context, units};
use super::{Answer, ECHO, MAXIMUM_LENGTH, Parser, number_text, read_number_prefix, whole_number_value};
use crate::locale::{Catalog, TemplateKey, TextKey};

/// What was understood, with what its data units are, which density its
/// pixels were read at, or that its mark is the nearest.
const ECHO_NOTE: TemplateKey<2> = TemplateKey::new("answer.echo_note", ["expression", "note"]);
const DECIMAL_UNITS: TextKey = TextKey::new("answer.decimal_units");
const BINARY_UNITS: TextKey = TextKey::new("answer.binary_units");
const MIXED_UNITS: TextKey = TextKey::new("answer.mixed_units");
const DENSITY_NOTE: TemplateKey<1> = TemplateKey::new("answer.dpi_note", ["dpi"]);
const NEAREST_MARK: TextKey = TextKey::new("answer.nearest_mark");
/// The words a density ends with (`144 dpi`), the words that may join it to a
/// unit (`at`), and the words that name a gas mark before its number.
const DENSITY_WORDS: TextKey = TextKey::new("answer.dpi_words");
const DENSITY_JOINS: TextKey = TextKey::new("answer.dpi_at");
const MARK_WORDS: TextKey = TextKey::new("answer.gas_mark_words");

/// What a query asks about: its value, the unit typed with it, and the
/// two together as the echo repeats them.
struct Quantity<'a> {
    value: f64,
    unit: &'a str,
    typed: String,
}

/// A value and one unit with nothing to convert to (`10 km`): what the
/// converter window can open on, and the two as they are typed.
pub(in crate::ui::start) struct BareValue {
    pub(in crate::ui::start) typed: String,
    pub(in crate::ui::start) prefill: Prefill,
}

/// The value and the single unit `query` holds, when it holds nothing else
/// and the unit's name settles on one unit.
pub(in crate::ui::start) fn bare_value(query: &str, catalog: &Catalog) -> Option<BareValue> {
    if query.len() > MAXIMUM_LENGTH || !query.bytes().any(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let text = spaced(query);
    let quantity = quantity(&text, catalog).filter(|quantity| quantity.value.is_finite())?;
    let unit = index(catalog).sole(quantity.unit)?;
    let category = CategoryRef(units()[unit].category());
    Some(BareValue {
        typed: quantity.typed,
        prefill: Prefill::Unit { category, from: UnitRef(unit), to: None, value: quantity.value, dpi: None },
    })
}

/// The conversion `query` asks for, in `catalog`'s numbers and units.
pub(super) fn conversion(query: &str, catalog: &Catalog) -> Option<Answer> {
    if !query.bytes().any(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let text = spaced(query);
    let places = places(&text, catalog);
    let names = index(catalog);
    for place in places {
        let Some(quantity) = quantity(place.left, catalog) else {
            continue;
        };
        let asked = |target: &str| names.resolve(quantity.unit, target);
        let table = units();
        match asked(place.right) {
            Resolved::Pair(from, to) => {
                return convert(&quantity, place.join, place.right, (from, to), (Context::default(), None), catalog);
            }
            Resolved::Declined => return None,
            Resolved::Unknown => {}
        }
        // A density ends the target only when a pixel is converted.
        if let Some((target, dpi)) = without_density(place.right, catalog) {
            if let Resolved::Pair(from, to) = asked(target) {
                if table[from].is_pixel() || table[to].is_pixel() {
                    return convert(&quantity, place.join, target, (from, to), (Context { dpi }, Some(dpi)), catalog);
                }
            }
        }
    }
    None
}

/// The value at the start of `left` and the unit typed with it: a number
/// then a unit, or a gas mark's word then its number (`gas mark 1/4`).
fn quantity<'a>(left: &'a str, catalog: &Catalog) -> Option<Quantity<'a>> {
    let comma_decimal = catalog.decimal() == ',';
    if let Some((value, unit)) = read_number_prefix(left, comma_decimal) {
        let unit = unit.trim();
        if !unit.is_empty() {
            let typed = format!("{} {unit}", number_text(value, catalog));
            return Some(Quantity { value, unit, typed });
        }
    }
    let left = left.trim();
    let lower = left.to_ascii_lowercase();
    for word in words(catalog, MARK_WORDS) {
        let Some(rest) = lower.strip_prefix(word.as_str()).filter(|rest| rest.starts_with(' ')) else {
            continue;
        };
        let value = match rest.trim() {
            "1/4" => 0.25,
            "1/2" => 0.5,
            number => whole_number_value(number, comma_decimal, |parser: &mut Parser<'_>| parser.number())?,
        };
        return Some(Quantity {
            value,
            unit: &left[..word.len()],
            typed: left.to_owned(),
        });
    }
    None
}

/// `text` without a density at its end (`at 144 dpi`, `@ 144 dpi`,
/// `144 ppi`), and the density.
fn without_density<'a>(text: &'a str, catalog: &Catalog) -> Option<(&'a str, f64)> {
    let listed = |key: TextKey, word: &str| {
        let word = normalized(word);
        words(catalog, key).iter().any(|listed| normalized(listed) == word)
    };
    let (rest, word) = text.trim_end().rsplit_once(' ')?;
    if !listed(DENSITY_WORDS, word) {
        return None;
    }
    let (rest, number) = rest.trim_end().rsplit_once(' ')?;
    let dpi = whole_number_value(number, catalog.decimal() == ',', |parser: &mut Parser<'_>| parser.number())?;
    let rest = rest.trim_end();
    let target = match rest.rsplit_once(' ') {
        Some((before, join)) if listed(DENSITY_JOINS, join) => before,
        _ => rest,
    };
    Some((target.trim(), dpi))
}

/// The conversion `quantity` asks for from the unit at index `from` to the
/// one at `to`, worded, when both measure the same kind and the unit has the
/// value.
fn convert(
    quantity: &Quantity<'_>,
    join: &str,
    target: &str,
    (from_at, to_at): (usize, usize),
    (context, stated_dpi): (Context, Option<f64>),
    catalog: &Catalog,
) -> Option<Answer> {
    let table = units();
    let (from, to) = (&table[from_at], &table[to_at]);
    let (result, base) = converted(quantity.value, from, to, context)?;
    // The units and an arrow or a word echo as typed; an equals sign as the
    // language's word, so the echo's own "=" is never doubled.
    let join = match join {
        "=" => equals_word(catalog),
        join => join,
    };
    let expression = format!("{} {join} {target}", quantity.typed);
    let note = if to.category() == Category::Data {
        Some(match (from.is_binary(), to.is_binary()) {
            (false, false) => catalog.text(DECIMAL_UNITS).to_owned(),
            (true, true) => catalog.text(BINARY_UNITS).to_owned(),
            _ => catalog.text(MIXED_UNITS).to_owned(),
        })
    } else if from.is_pixel() || to.is_pixel() {
        Some(catalog.fill(DENSITY_NOTE, [&number_text(context.dpi, catalog)]))
    } else if to.is_nearest(base) {
        Some(catalog.text(NEAREST_MARK).to_owned())
    } else {
        None
    };
    let echo = match note {
        Some(note) => catalog.fill(ECHO_NOTE, [&expression, &note]),
        None => catalog.fill(ECHO, [&expression]),
    };
    let open_with = Prefill::Unit {
        category: CategoryRef(to.category()),
        from: UnitRef(from_at),
        to: Some(UnitRef(to_at)),
        value: quantity.value,
        dpi: stated_dpi,
    };
    Some(Answer {
        open_with: Some(open_with),
        ..Answer::plain(echo, result_in(result, to, catalog))
    })
}
