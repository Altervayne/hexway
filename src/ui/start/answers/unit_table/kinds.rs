//! What a unit measures and where it is listed, and how a unit converts: the kinds, the browsing groups
//! and the conversion forms, with the catalog keys of the kinds' and groups' names.

// -- Crate Imports --
use crate::locale::TextKey;

/// What a unit measures; units convert only within their kind. The first eleven are the kinds Start
/// has always known, and a later kind comes after them in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::ui::start::answers) enum Category {
    Length,
    Area,
    Volume,
    Mass,
    Temperature,
    Speed,
    Time,
    Data,
    Energy,
    Pressure,
    Angle,
    Power,
    Frequency,
    FuelEconomy,
    Charge,
    DoseEquivalent,
    AbsorbedDose,
    Activity,
    Exposure,
    LuminousIntensity,
    Luminance,
    Illuminance,
    LuminousFlux,
    Force,
}

/// Every kind, in listing order.
#[cfg_attr(not(test), expect(dead_code, reason = "the converter window lists the kinds and groups"))]
pub(in crate::ui::start::answers) const CATEGORIES: [Category; 24] = [
    Category::Length,
    Category::Area,
    Category::Volume,
    Category::Mass,
    Category::Temperature,
    Category::Speed,
    Category::Time,
    Category::Data,
    Category::Energy,
    Category::Pressure,
    Category::Angle,
    Category::Power,
    Category::Frequency,
    Category::FuelEconomy,
    Category::Charge,
    Category::DoseEquivalent,
    Category::AbsorbedDose,
    Category::Activity,
    Category::Exposure,
    Category::LuminousIntensity,
    Category::Luminance,
    Category::Illuminance,
    Category::LuminousFlux,
    Category::Force,
];

impl Category {
    /// The catalog key of the kind's name.
    #[cfg_attr(not(test), expect(dead_code, reason = "the converter window lists the kinds and groups"))]
    pub(in crate::ui::start::answers) fn name(self) -> TextKey {
        match self {
            Category::Length => TextKey::new("unit.category.length"),
            Category::Area => TextKey::new("unit.category.area"),
            Category::Volume => TextKey::new("unit.category.volume"),
            Category::Mass => TextKey::new("unit.category.mass"),
            Category::Temperature => TextKey::new("unit.category.temperature"),
            Category::Speed => TextKey::new("unit.category.speed"),
            Category::Time => TextKey::new("unit.category.time"),
            Category::Data => TextKey::new("unit.category.data"),
            Category::Energy => TextKey::new("unit.category.energy"),
            Category::Pressure => TextKey::new("unit.category.pressure"),
            Category::Angle => TextKey::new("unit.category.angle"),
            Category::Power => TextKey::new("unit.category.power"),
            Category::Frequency => TextKey::new("unit.category.frequency"),
            Category::FuelEconomy => TextKey::new("unit.category.fuel_economy"),
            Category::Charge => TextKey::new("unit.category.charge"),
            Category::DoseEquivalent => TextKey::new("unit.category.dose_equivalent"),
            Category::AbsorbedDose => TextKey::new("unit.category.absorbed_dose"),
            Category::Activity => TextKey::new("unit.category.activity"),
            Category::Exposure => TextKey::new("unit.category.exposure"),
            Category::LuminousIntensity => TextKey::new("unit.category.luminous_intensity"),
            Category::Luminance => TextKey::new("unit.category.luminance"),
            Category::Illuminance => TextKey::new("unit.category.illuminance"),
            Category::LuminousFlux => TextKey::new("unit.category.luminous_flux"),
            Category::Force => TextKey::new("unit.category.force"),
        }
    }
}

/// A browsing header inside a kind's list of units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::start::answers) enum Group {
    /// The plain list: no header.
    Ungrouped,
    Absolute,
    Astronomy,
    Atomic,
    Battery,
    Binary,
    Bits,
    Calendar,
    Cgs,
    Customary,
    Decimal,
    Explosive,
    Fun,
    Gems,
    Heat,
    Historical,
    Horsepower,
    Kitchen,
    Legacy,
    Mechanical,
    Medical,
    Metric,
    Military,
    Oven,
    Physics,
    Planck,
    Rotation,
    Si,
    Small,
    Typography,
    Weather,
}

impl Group {
    /// The catalog key of the header, if the group has one.
    #[cfg_attr(not(test), expect(dead_code, reason = "the converter window lists the kinds and groups"))]
    pub(in crate::ui::start::answers) fn name(self) -> Option<TextKey> {
        match self {
            Group::Ungrouped => None,
            Group::Absolute => Some(TextKey::new("unit.group.absolute")),
            Group::Astronomy => Some(TextKey::new("unit.group.astronomy")),
            Group::Atomic => Some(TextKey::new("unit.group.atomic")),
            Group::Battery => Some(TextKey::new("unit.group.battery")),
            Group::Binary => Some(TextKey::new("unit.group.binary")),
            Group::Bits => Some(TextKey::new("unit.group.bits")),
            Group::Calendar => Some(TextKey::new("unit.group.calendar")),
            Group::Cgs => Some(TextKey::new("unit.group.cgs")),
            Group::Customary => Some(TextKey::new("unit.group.customary")),
            Group::Decimal => Some(TextKey::new("unit.group.decimal")),
            Group::Explosive => Some(TextKey::new("unit.group.explosive")),
            Group::Fun => Some(TextKey::new("unit.group.fun")),
            Group::Gems => Some(TextKey::new("unit.group.gems")),
            Group::Heat => Some(TextKey::new("unit.group.heat")),
            Group::Historical => Some(TextKey::new("unit.group.historical")),
            Group::Horsepower => Some(TextKey::new("unit.group.horsepower")),
            Group::Kitchen => Some(TextKey::new("unit.group.kitchen")),
            Group::Legacy => Some(TextKey::new("unit.group.legacy")),
            Group::Mechanical => Some(TextKey::new("unit.group.mechanical")),
            Group::Medical => Some(TextKey::new("unit.group.medical")),
            Group::Metric => Some(TextKey::new("unit.group.metric")),
            Group::Military => Some(TextKey::new("unit.group.military")),
            Group::Oven => Some(TextKey::new("unit.group.oven")),
            Group::Physics => Some(TextKey::new("unit.group.physics")),
            Group::Planck => Some(TextKey::new("unit.group.planck")),
            Group::Rotation => Some(TextKey::new("unit.group.rotation")),
            Group::Si => Some(TextKey::new("unit.group.si")),
            Group::Small => Some(TextKey::new("unit.group.small")),
            Group::Typography => Some(TextKey::new("unit.group.typography")),
            Group::Weather => Some(TextKey::new("unit.group.weather")),
        }
    }
}

/// How a unit converts to and from its kind's base unit.
#[derive(Clone, Copy, Debug)]
pub(in crate::ui::start::answers) enum Conv {
    /// `base = value * factor`.
    Linear(f64),
    /// `base = (value + offset) * factor`.
    Affine { factor: f64, offset: f64 },
    /// `base = k / value * factor`: a consumption, where less is more.
    Inverse { k: f64, factor: f64 },
    /// A pixel: `base = value * inch_metres / dpi`.
    PerDpi { inch_metres: f64 },
    /// A lookup of `(key, base)` rows in ascending key order, with no formula between them.
    Table(&'static [(f64, f64)]),
}
