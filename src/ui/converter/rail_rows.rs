//! The category rail's rows: the five groups and what each lists, in the
//! order the rail shows them, and the name each row carries. A kind whose
//! catalog name is too long for the rail has a short one of its own; the
//! search reads both.

// -- Crate Imports --
use crate::locale::{Catalog, TextKey};
use crate::ui::start::converter_core::{CategoryRef, unit_named};

/// A group of rows under one header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RailGroup {
    Everyday,
    Science,
    Radiation,
    Light,
    Tools,
}

impl RailGroup {
    /// The key of the header's words.
    pub(super) fn name(self) -> TextKey {
        match self {
            RailGroup::Everyday => TextKey::new("converter.rail.everyday"),
            RailGroup::Science => TextKey::new("converter.rail.science"),
            RailGroup::Radiation => TextKey::new("converter.rail.radiation"),
            RailGroup::Light => TextKey::new("converter.rail.light"),
            RailGroup::Tools => TextKey::new("converter.rail.tools"),
        }
    }
}

/// A page of the Tools group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Tool {
    Colour,
    Bases,
}

impl Tool {
    pub(super) fn name(self) -> TextKey {
        match self {
            Tool::Colour => TextKey::new("converter.rail.colour"),
            Tool::Bases => TextKey::new("converter.rail.bases"),
        }
    }

    /// The other words the search finds the page by, apart from its name.
    pub(super) fn aliases(self) -> TextKey {
        match self {
            Tool::Colour => TextKey::new("converter.rail.colour_aliases"),
            Tool::Bases => TextKey::new("converter.rail.bases_aliases"),
        }
    }
}

/// One row of the rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RailRow {
    Header(RailGroup),
    Category(CategoryRef),
    Tool(Tool),
}

/// Each group's kinds, in the order the rail lists them, each named by one
/// of its units' catalog ids.
const GROUPS: [(RailGroup, &[&str]); 4] = [
    (RailGroup::Everyday, &["km", "m2", "l", "kg", "c", "kmh", "h", "gb", "mpg_us"]),
    (RailGroup::Science, &["kcal", "kw", "bar", "newton", "deg", "mhz", "mah"]),
    (RailGroup::Radiation, &["msv", "gy", "bq", "roentgen"]),
    (RailGroup::Light, &["cd", "nit", "lux", "lm"]),
];

/// Every row of the rail at rest, headers included.
pub(super) fn rail_rows() -> Vec<RailRow> {
    let mut rows = Vec::new();
    for (group, units) in GROUPS {
        rows.push(RailRow::Header(group));
        rows.extend(units.iter().filter_map(|id| unit_named(id)).map(|unit| RailRow::Category(unit.category())));
    }
    rows.push(RailRow::Header(RailGroup::Tools));
    rows.extend([RailRow::Tool(Tool::Colour), RailRow::Tool(Tool::Bases)]);
    rows
}

/// The rows that show a page, kinds and Tools pages alike, in the order the
/// rail lists them.
pub(super) fn listed_places() -> Vec<RailRow> {
    rail_rows().into_iter().filter(|row| !matches!(row, RailRow::Header(_))).collect()
}

/// The kinds in the order the rail lists them.
#[cfg(test)]
pub(super) fn listed_categories() -> Vec<CategoryRef> {
    rail_rows()
        .into_iter()
        .filter_map(|row| match row {
            RailRow::Category(category) => Some(category),
            _ => None,
        })
        .collect()
}

/// The key of the name the rail shows for `category`, when the kind's own
/// name is too long for a row.
pub(super) fn short_name(category: CategoryRef) -> Option<TextKey> {
    match category.name().key() {
        "unit.category.dose_equivalent" => Some(TextKey::new("converter.rail.dose_equivalent")),
        "unit.category.fuel_economy" => Some(TextKey::new("converter.rail.fuel_economy")),
        _ => None,
    }
}

/// The name `category` shows in the rail, in `catalog`'s language.
pub(super) fn rail_name(category: CategoryRef, catalog: &Catalog) -> &str {
    catalog.text(short_name(category).unwrap_or(category.name()))
}
