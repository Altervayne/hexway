//! The unit core Start and the converter window share. Both read the same
//! table, convert with the same arithmetic (the offset scales' cancellation
//! rule included), show numbers to the same six figures and write a result
//! with its unit by the same function, so an answer in Start and the window's
//! result can never disagree. The tables stay private to `answers`; this file
//! hands out handles (`CategoryRef`, `UnitRef`) and functions over them, and
//! `Prefill`, what an answer hands the window to open on.

// -- Crate Imports --
use super::bases;
use super::unit_figures::shown_number;
use super::unit_table::{APPROXIMATE, BRAND, CONVENTION, Category, Context, HISTORICAL, Unit, units};
use crate::locale::{Catalog, TextKey, folded_needle, locate, offered_languages};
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

/// The catalogs a search reads: `catalog` and every bundled language, so a
/// name typed in any of them is found whichever language shows.
pub(in crate::ui) fn search_languages(catalog: &Catalog) -> Vec<&Catalog> {
    let mut languages = vec![catalog];
    for other in offered_languages().filter_map(Catalog::bundled) {
        if other.tag() != catalog.tag() {
            languages.push(other);
        }
    }
    languages
}

/// How well a search matches a thing, best first when ordered: where it
/// falls (0 at the start of a name, 1 at a word, 2 inside), a whole name
/// before part of one, and the active language before another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::ui) struct Closeness {
    rank: u8,
    partial: bool,
    foreign: bool,
}

/// The closeness of the folded `needle` to the best of `names`, each with
/// the place of its language in `search_languages` (0 is the active one).
/// A name is a catalog text; its pieces split at `|` and `,` count as whole
/// names.
pub(in crate::ui) fn closeness<'a>(names: impl IntoIterator<Item = (usize, &'a str)>, needle: &[char]) -> Option<Closeness> {
    names
        .into_iter()
        .filter_map(|(language, text)| {
            let (.., rank) = locate(text, needle)?;
            let whole = text.split(['|', ',']).map(str::trim).any(|piece| {
                locate(piece, needle).is_some_and(|(start, end, _)| start == 0 && end == piece.len())
            });
            Some(Closeness { rank, partial: !whole, foreign: language > 0 })
        })
        .min()
}

/// The units whose symbol, typed names or display names, in `catalog`'s
/// language or any bundled one, hold `query`, folded, best match first and
/// then in the table's order.
pub(in crate::ui) fn unit_matches(query: &str, catalog: &Catalog) -> Vec<(Closeness, UnitRef)> {
    let needle = folded_needle(query);
    if needle.is_empty() {
        return Vec::new();
    }
    let languages = search_languages(catalog);
    let mut hits: Vec<(Closeness, usize)> = Vec::new();
    for (at, unit) in units().iter().enumerate() {
        let names = languages
            .iter()
            .enumerate()
            .flat_map(|(place, language)| [unit.line(), unit.name(), unit.plural()].map(|key| (place, language.text(key))));
        if let Some(found) = closeness(names, &needle) {
            hits.push((found, at));
        }
    }
    hits.sort_unstable();
    hits.into_iter().map(|(found, at)| (found, UnitRef(at))).collect()
}

/// The units `unit_matches` finds, best first.
pub(in crate::ui) fn unit_hits(query: &str, catalog: &Catalog) -> Vec<UnitRef> {
    unit_matches(query, catalog).into_iter().map(|(_, unit)| unit).collect()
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
    pub(super) fn unit(self) -> &'static Unit {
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

// Reading and writing numbers with their units, in `converter_texts`.
pub(in crate::ui) use super::converter_texts::{read_mark, read_number, result_text, value_text};
pub(super) use super::converter_texts::{result_in, symbol_of};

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
