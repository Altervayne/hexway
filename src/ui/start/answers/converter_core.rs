//! The unit core Start and the converter window share. Both read the same
//! table, convert with the same arithmetic (the offset scales' cancellation
//! rule included), show numbers to the same six figures and write a result
//! with its unit by the same function, so an answer in Start and the window's
//! result can never disagree. The tables stay private to `answers`; this file
//! hands out handles (`CategoryRef`, `UnitRef`) and functions over them, and
//! `Prefill`, what an answer hands the window to open on.

// -- Crate Imports --
use super::bases;
use super::number_reading::{Parser, read_number_prefix, whole_number_value};
use super::unit_figures::shown_number;
use super::unit_table::{APPROXIMATE, BRAND, CONVENTION, Category, Context, HISTORICAL, Unit, units};
use crate::locale::{Catalog, TextKey, folded_needle, locate};
use crate::render::theme::Rgb8;

/// The pixel density a pixel is read at unless it is told another.
pub(in crate::ui) const DEFAULT_DPI: f64 = super::unit_table::DEFAULT_DPI;

/// What the converter window opens on, as an answer in Start hands it over.
#[derive(Clone, Debug, PartialEq)]
pub enum Prefill {
    /// A value in a unit, of a kind. `to` is left to the window's memory
    /// when the query named no unit to convert to, and `dpi` is the density
    /// the query stated for a pixel, if it did.
    Unit {
        category: CategoryRef,
        from: UnitRef,
        to: Option<UnitRef>,
        value: f64,
        dpi: Option<f64>,
    },
    /// A colour with its alpha.
    Colour { rgb: Rgb8, alpha: u8 },
    /// A whole number, and the base it was typed in.
    Bases { value: u64, base: u32 },
}

/// A kind of unit (length, mass, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CategoryRef(pub(super) Category);

/// One unit, by its place in the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitRef(pub(super) usize);

// ###########
// # Listing #
// ###########

/// Every kind, in listing order.
pub(in crate::ui) fn categories() -> Vec<CategoryRef> {
    let mut listed: Vec<Category> = Vec::new();
    for unit in units() {
        if !listed.contains(&unit.category()) {
            listed.push(unit.category());
        }
    }
    listed.into_iter().map(CategoryRef).collect()
}

/// The units of `category` in the order a picker lists them: by browsing
/// group, in the order the table first meets each, then by size.
pub(in crate::ui) fn units_of(category: CategoryRef) -> Vec<UnitRef> {
    let table = units();
    let members: Vec<usize> = (0..table.len()).filter(|&at| table[at].category() == category.0).collect();
    let group_rank = |at: usize| members.iter().position(|&other| table[other].group() == table[at].group());
    let size = |at: usize| table[at].base_of(1.0, Context::default()).unwrap_or(f64::MAX);
    let mut listed = members.clone();
    listed.sort_by(|&left, &right| {
        group_rank(left)
            .cmp(&group_rank(right))
            .then(size(left).partial_cmp(&size(right)).unwrap_or(std::cmp::Ordering::Equal))
    });
    listed.into_iter().map(UnitRef).collect()
}

/// The unit whose catalog id is `id` (`km` for `unit.km`).
pub(in crate::ui) fn unit_named(id: &str) -> Option<UnitRef> {
    units().iter().position(|unit| unit.id() == id).map(UnitRef)
}

/// The units whose symbol, typed names or display names, in `catalog`'s
/// language or English, hold `query`, folded; those that start a name or a
/// word first, then in the table's order.
pub(in crate::ui) fn unit_hits(query: &str, catalog: &Catalog) -> Vec<UnitRef> {
    let needle = folded_needle(query);
    if needle.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(u8, usize)> = Vec::new();
    for (at, unit) in units().iter().enumerate() {
        let best = [catalog, Catalog::english()]
            .into_iter()
            .flat_map(|language| [unit.line(), unit.name(), unit.plural()].map(|key| language.text(key)))
            .filter_map(|text| locate(text, &needle).map(|(.., rank)| rank))
            .min();
        if let Some(rank) = best {
            hits.push((rank, at));
        }
    }
    hits.sort_unstable();
    hits.into_iter().map(|(_, at)| UnitRef(at)).collect()
}

impl CategoryRef {
    /// The key of the kind's name.
    pub(in crate::ui) fn name(self) -> TextKey {
        self.0.name()
    }

    /// Whether it is data size, whose answers say which units they are in.
    pub(in crate::ui) fn is_data(self) -> bool {
        self.0 == Category::Data
    }
}

impl UnitRef {
    fn unit(self) -> &'static Unit {
        &units()[self.0]
    }

    /// The id the catalog's keys end with.
    pub(in crate::ui) fn id(self) -> &'static str {
        self.unit().id()
    }

    pub(in crate::ui) fn category(self) -> CategoryRef {
        CategoryRef(self.unit().category())
    }

    /// The symbol, as `catalog` writes it.
    pub(in crate::ui) fn symbol(self, catalog: &Catalog) -> String {
        symbol_of(self.unit(), catalog).to_owned()
    }

    /// The keys of the display name, singular and plural.
    pub(in crate::ui) fn name(self) -> TextKey {
        self.unit().name()
    }

    pub(in crate::ui) fn plural(self) -> TextKey {
        self.unit().plural()
    }

    /// The key of the tooltip, for a unit that has one.
    pub(in crate::ui) fn tip(self) -> Option<TextKey> {
        self.unit().tip()
    }

    /// The key of the browsing group's header, for a unit in one.
    pub(in crate::ui) fn group_name(self) -> Option<TextKey> {
        self.unit().group().name()
    }

    pub(in crate::ui) fn is_historical(self) -> bool {
        self.unit().has(HISTORICAL)
    }

    pub(in crate::ui) fn is_approximate(self) -> bool {
        self.unit().has(APPROXIMATE)
    }

    pub(in crate::ui) fn is_convention(self) -> bool {
        self.unit().has(CONVENTION)
    }

    pub(in crate::ui) fn is_brand(self) -> bool {
        self.unit().has(BRAND)
    }

    /// Whether the unit is the pixel, which needs a density.
    pub(in crate::ui) fn is_pixel(self) -> bool {
        self.unit().is_pixel()
    }

    /// Whether the unit is read from a table (a gas mark).
    pub(in crate::ui) fn is_table(self) -> bool {
        self.unit().is_table()
    }

    /// Whether it is a binary data unit, a whole power of 1024 bytes.
    pub(in crate::ui) fn is_binary(self) -> bool {
        self.unit().is_binary()
    }
}

// ##############
// # Arithmetic #
// ##############

/// Whether a pixel can be read at `dpi`.
pub(in crate::ui) fn dpi_in_range(dpi: f64) -> bool {
    Context::dpi_in_range(dpi)
}

/// A reading on an offset scale closer to zero than this part of the numbers
/// it is the difference of is zero: it is the rounding of the subtraction.
const CANCELLATION: f64 = 1e-12;

/// `value` of `from` in `to`, and the kind's base value it passed through, or
/// `None` when a unit has no such value or the result is not finite. The one
/// conversion both Start and the window use.
pub(super) fn converted(value: f64, from: &Unit, to: &Unit, context: Context) -> Option<(f64, f64)> {
    let base = from.base_of(value, context)?;
    let mut result = to.value_of(base, context)?;
    if !result.is_finite() {
        return None;
    }
    if result.abs() < CANCELLATION * to.cancellation_scale(base) {
        result = 0.0;
    }
    Some((result, base))
}

/// `value` of `from` in `to`, with pixels read at `dpi`.
pub(in crate::ui) fn convert(value: f64, from: UnitRef, to: UnitRef, dpi: f64) -> Option<f64> {
    converted(value, from.unit(), to.unit(), Context { dpi }).map(|(result, _)| result)
}

// #########
// # Texts #
// #########

/// `value` to six significant figures in `catalog`'s numbers, as a power of
/// ten when it is too large or too small to show plainly.
pub(in crate::ui) fn shown(value: f64, catalog: &Catalog) -> String {
    shown_number(value, catalog)
}

/// The number at the start of `text`, perhaps negative, as `catalog`'s
/// language reads numbers, and the text after it.
pub(in crate::ui) fn read_number<'a>(text: &'a str, catalog: &Catalog) -> Option<(f64, &'a str)> {
    read_number_prefix(text, catalog.decimal() == ',')
}

/// `unit`'s symbol in `catalog`.
pub(super) fn symbol_of<'a>(unit: &Unit, catalog: &'a Catalog) -> &'a str {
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
pub(super) fn result_in(result: f64, to: &Unit, catalog: &Catalog) -> String {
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

// #########
// # Bases #
// #########

/// The whole number `text` holds and the base it is written in (stated by a
/// word or a prefix, else decimal).
pub(in crate::ui) fn read_whole(text: &str, catalog: &Catalog) -> Option<(u64, u32)> {
    bases::read_value(text, catalog)
}

/// `value` written in `base`: hexadecimal in capitals, without a prefix.
pub(in crate::ui) fn written(value: u64, base: u32) -> String {
    bases::written(value, base)
}
