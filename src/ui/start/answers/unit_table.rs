// The files under unit_table/ were generated once and are maintained by hand.

//! Every unit Start and the converter window convert between: its kind, its
//! browsing group, how many of the kind's base unit it holds (and, for a
//! temperature, how far its zero sits from the base's, or the table it is read
//! from), its flags, and the catalog keys of its line (its symbol and the
//! names it is typed as), its display name and its tooltip. The bases are the
//! metre, the square metre, the litre, the kilogram, the kelvin, the metre per
//! second, the second, the byte, the joule, the pascal, the degree, the watt,
//! the hertz, the kilometre per litre, the coulomb, the sievert, the gray, the
//! becquerel, the coulomb per kilogram, the candela, the candela per square
//! metre, the lux, the lumen and the newton. Data units are decimal (powers of
//! 1000) unless they hold a power of 1024, which makes them binary.

// Submodules.
mod area_volume;
mod data_energy;
mod kinds;
mod length;
mod light;
mod mass_heat;
mod motion;
mod pressure_power;
mod radiation;

// -- Std Imports --
use std::sync::OnceLock;

// -- Crate Imports --
use crate::locale::TextKey;

#[cfg_attr(not(test), expect(unused_imports, reason = "the converter window lists the kinds"))]
pub(super) use kinds::CATEGORIES;
pub(super) use kinds::{Category, Conv, Group};

/// The flags of a unit.
pub(super) const HISTORICAL: u8 = 1;
pub(super) const APPROXIMATE: u8 = 2;
pub(super) const CONVENTION: u8 = 4;
/// A brand's product: dropping every unit with this flag leaves a consistent table.
pub(super) const BRAND: u8 = 8;
/// A unit Start knew before the table grew: it wins a name it shares with a later unit.
pub(super) const LEGACY: u8 = 16;

const KIBI: f64 = 1024.0;
const MEBI: f64 = KIBI * KIBI;
const GIBI: f64 = MEBI * KIBI;
const TEBI: f64 = GIBI * KIBI;
const PEBI: f64 = TEBI * KIBI;
const EXBI: f64 = PEBI * KIBI;

/// The pixel density a pixel is read at unless a query says otherwise, and the
/// densities a pixel accepts.
pub(super) const DEFAULT_DPI: f64 = 96.0;
const MINIMUM_DPI: f64 = 1.0;
const MAXIMUM_DPI: f64 = 9600.0;

/// A gas mark's kelvin: the mark, and the oven's temperature (a Celsius figure
/// plus 273.15). No formula lies between the rows.
const GAS_MARKS: [(f64, f64); 12] = [
    (0.25, 383.15), (0.5, 393.15), (1.0, 413.15), (2.0, 423.15),
    (3.0, 443.15), (4.0, 453.15), (5.0, 463.15), (6.0, 473.15),
    (7.0, 493.15), (8.0, 503.15), (9.0, 513.15), (10.0, 533.15),
];
/// How far a mark's number may be from a row's and still be that row, and how
/// far two temperatures may be and still be the same.
const KEY_TOLERANCE: f64 = 1e-9;
const BASE_TOLERANCE: f64 = 1e-6;
/// The farthest a temperature may be from a mark's and still read as it.
const MARK_REACH: f64 = 10.0;

/// What a conversion needs besides the numbers.
#[derive(Clone, Copy, Debug)]
pub(super) struct Context {
    pub(super) dpi: f64,
}

impl Default for Context {
    fn default() -> Context {
        Context { dpi: DEFAULT_DPI }
    }
}

impl Context {
    /// Whether a pixel can be read at this density.
    pub(super) fn dpi_in_range(dpi: f64) -> bool {
        (MINIMUM_DPI..=MAXIMUM_DPI).contains(&dpi)
    }
}

/// One unit: its kind, group, conversion and flags, and the catalog keys of
/// its line, its display name and its tooltip.
#[derive(Clone, Copy, Debug)]
pub(super) struct Unit {
    category: Category,
    group: Group,
    conv: Conv,
    flags: u8,
    line: TextKey,
    name: TextKey,
    plural: TextKey,
    tip: Option<TextKey>,
}

const fn unit(category: Category, group: Group, conv: Conv, flags: u8, line: TextKey, name: TextKey, plural: TextKey) -> Unit {
    Unit { category, group, conv, flags, line, name, plural, tip: None }
}

#[expect(clippy::too_many_arguments, reason = "one row of the table, each argument a column")]
const fn noted(
    category: Category,
    group: Group,
    conv: Conv,
    flags: u8,
    line: TextKey,
    name: TextKey,
    plural: TextKey,
    tip: TextKey,
) -> Unit {
    Unit { category, group, conv, flags, line, name, plural, tip: Some(tip) }
}

impl Unit {
    pub(super) fn category(&self) -> Category {
        self.category
    }

    pub(super) fn line(&self) -> TextKey {
        self.line
    }

    /// Whether a unit measuring fuel economy refuses `value`: neither zero
    /// nor a negative figure means anything.
    fn refuses(&self, value: f64) -> bool {
        self.category == Category::FuelEconomy && (value.is_nan() || value <= 0.0)
    }

    /// `value` of this unit in the kind's base unit, or `None` when the unit
    /// has no such value: a fuel economy at or below zero, a gas mark off the
    /// table, a pixel at a density out of range.
    pub(super) fn base_of(&self, value: f64, context: Context) -> Option<f64> {
        if self.refuses(value) {
            return None;
        }
        match self.conv {
            Conv::Linear(factor) => Some(value * factor),
            Conv::Affine { factor, offset } => Some((value + offset) * factor),
            Conv::Inverse { k, factor } => Some(k / value * factor),
            Conv::PerDpi { inch_metres } => {
                Context::dpi_in_range(context.dpi).then(|| value * inch_metres / context.dpi)
            }
            Conv::Table(rows) => rows
                .iter()
                .find(|(key, _)| (key - value).abs() < KEY_TOLERANCE)
                .map(|(_, base)| *base),
        }
    }

    /// `base` of the kind's base unit in this unit, or `None` when it has no
    /// such value: a temperature too far from every gas mark, a pixel at a
    /// density out of range. A table reads the row nearest `base`, the lower
    /// one when two are as near.
    pub(super) fn value_of(&self, base: f64, context: Context) -> Option<f64> {
        if self.refuses(base) {
            return None;
        }
        match self.conv {
            Conv::Linear(factor) => Some(base / factor),
            Conv::Affine { factor, offset } => Some(base / factor - offset),
            Conv::Inverse { k, factor } => Some(k * factor / base),
            Conv::PerDpi { inch_metres } => {
                Context::dpi_in_range(context.dpi).then(|| base * context.dpi / inch_metres)
            }
            Conv::Table(rows) => {
                let mut nearest: Option<(f64, f64)> = None;
                for (key, row) in rows {
                    let distance = (row - base).abs();
                    if nearest.is_none_or(|(_, held)| distance < held - BASE_TOLERANCE) {
                        nearest = Some((*key, distance));
                    }
                }
                nearest.filter(|(_, distance)| *distance <= MARK_REACH + BASE_TOLERANCE).map(|(key, _)| key)
            }
        }
    }

    /// Whether a value read from `base` is only the nearest one the unit has:
    /// a gas mark for a temperature between two marks.
    pub(super) fn is_nearest(&self, base: f64) -> bool {
        match self.conv {
            Conv::Table(rows) => !rows.iter().any(|(_, row)| (row - base).abs() < BASE_TOLERANCE),
            _ => false,
        }
    }

    /// Whether it is a binary data unit: a whole power of 1024 bytes.
    pub(super) fn is_binary(&self) -> bool {
        let Conv::Linear(bytes) = self.conv else {
            return false;
        };
        self.category == Category::Data
            && bytes >= KIBI
            && bytes.fract() == 0.0
            && (bytes as u64).is_power_of_two()
            && (bytes as u64).trailing_zeros() % 10 == 0
    }

    /// The size of the numbers a value read from `base` is the difference of, for a scale whose
    /// zero is offset from the base's; the rounding of that difference is small beside it. Zero
    /// for any other unit, whose value is a plain quotient.
    pub(super) fn cancellation_scale(&self, base: f64) -> f64 {
        match self.conv {
            Conv::Affine { factor, offset } if offset != 0.0 => (base / factor).abs(),
            _ => 0.0,
        }
    }

    /// Whether it is a pixel, which is the size of its density.
    pub(super) fn is_pixel(&self) -> bool {
        matches!(self.conv, Conv::PerDpi { .. })
    }

    /// Whether it is read from a table.
    pub(super) fn is_table(&self) -> bool {
        matches!(self.conv, Conv::Table(_))
    }

    /// Whether it carries `flag`.
    pub(super) fn has(&self, flag: u8) -> bool {
        self.flags & flag != 0
    }
}

/// What the converter window reads of a unit; Start shows its symbol and
/// reads its typed names only.
#[cfg_attr(not(test), expect(dead_code, reason = "the converter window lists names, tooltips and groups"))]
impl Unit {
    /// The id the catalog's keys end with: `km` for `unit.km`.
    pub(super) fn id(&self) -> &'static str {
        self.line.key().strip_prefix("unit.").unwrap_or_default()
    }

    pub(super) fn group(&self) -> Group {
        self.group
    }

    /// The key of the display name in the singular.
    pub(super) fn name(&self) -> TextKey {
        self.name
    }

    /// The key of the display name in the plural.
    pub(super) fn plural(&self) -> TextKey {
        self.plural
    }

    /// The key of the tooltip, for a unit that has one.
    pub(super) fn tip(&self) -> Option<TextKey> {
        self.tip
    }

    /// The conversion itself.
    pub(super) fn conv(&self) -> Conv {
        self.conv
    }
}

/// Every unit, by kind, in listing order.
pub(super) fn units() -> &'static [Unit] {
    static ALL: OnceLock<Vec<Unit>> = OnceLock::new();
    ALL.get_or_init(|| {
        [
            length::LENGTH,
            area_volume::AREA,
            area_volume::VOLUME,
            mass_heat::MASS,
            mass_heat::TEMPERATURE,
            motion::SPEED,
            motion::TIME,
            data_energy::DATA,
            data_energy::ENERGY,
            pressure_power::PRESSURE,
            pressure_power::ANGLE,
            pressure_power::POWER,
            motion::FREQUENCY,
            motion::FUEL_ECONOMY,
            radiation::CHARGE,
            radiation::DOSE_EQUIVALENT,
            radiation::ABSORBED_DOSE,
            radiation::ACTIVITY,
            radiation::EXPOSURE,
            light::LUMINOUS_INTENSITY,
            light::LUMINANCE,
            light::ILLUMINANCE,
            light::LUMINOUS_FLUX,
            pressure_power::FORCE,
        ]
        .concat()
    })
}
