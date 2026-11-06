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

impl Category {
    /// The order a picker lists the kind's browsing groups in. A group the
    /// list leaves out follows the others, in the table's order.
    pub(in crate::ui::start::answers) fn group_order(self) -> &'static [Group] {
        use Group::{
            Absolute, Astronomy, Atomic, Battery, Binary, Bits, Calendar, Cgs, Common, Customary, Decimal, Electrical,
            Explosive, Fun, Gems, Heat, Historical, Horsepower, Imperial, Kitchen, Legacy, Mechanical, Medical, Metric,
            Military, Oven, Physics, Planck, Rotation, Si, Small, Typography, Weather,
        };
        match self {
            Category::Length => &[Metric, Small, Planck, Imperial, Astronomy, Typography, Historical, Fun],
            Category::Area => &[Metric, Imperial, Small, Historical, Fun],
            Category::Volume => &[Metric, Kitchen, Imperial, Customary, Historical, Fun],
            Category::Mass => &[Metric, Imperial, Gems, Historical, Atomic, Planck, Astronomy],
            Category::Temperature => &[Common, Absolute, Historical, Oven, Planck],
            Category::Speed => &[Metric, Imperial, Physics, Fun],
            Category::Time => &[Si, Common, Calendar, Astronomy, Fun, Planck],
            Category::Data => &[Decimal, Binary, Bits],
            Category::Energy => &[Si, Heat, Electrical, Mechanical, Cgs, Atomic, Explosive, Planck, Fun],
            Category::Pressure => &[Si, Customary, Medical, Weather],
            Category::Angle => &[Common, Military],
            Category::Power => &[Si, Horsepower, Heat],
            Category::Frequency => &[Si, Rotation],
            Category::FuelEconomy => &[Metric, Customary],
            Category::Charge => &[Si, Battery, Atomic, Historical, Planck],
            Category::DoseEquivalent | Category::Activity => &[Si, Legacy, Fun],
            Category::AbsorbedDose | Category::Exposure => &[Si, Legacy],
            Category::LuminousIntensity => &[Si, Historical],
            Category::Luminance => &[Si, Cgs, Customary],
            Category::Illuminance => &[Si, Customary, Cgs],
            Category::LuminousFlux => &[Si],
            Category::Force => &[Si, Customary, Cgs, Planck],
        }
    }

    /// Whether the kind's units keep the table's order inside a group rather
    /// than going by size: a scale with an offset, or a consumption.
    pub(in crate::ui::start::answers) fn keeps_table_order(self) -> bool {
        matches!(self, Category::Temperature | Category::FuelEconomy)
    }
}

/// A browsing header inside a kind's list of units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::start::answers) enum Group {
    Absolute,
    Astronomy,
    Atomic,
    Battery,
    Binary,
    Bits,
    Calendar,
    Cgs,
    Common,
    Customary,
    Decimal,
    Electrical,
    Explosive,
    Fun,
    Gems,
    Heat,
    Historical,
    Horsepower,
    Imperial,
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
    /// The catalog key of the header.
    pub(in crate::ui::start::answers) fn name(self) -> TextKey {
        match self {
            Group::Absolute => TextKey::new("unit.group.absolute"),
            Group::Astronomy => TextKey::new("unit.group.astronomy"),
            Group::Atomic => TextKey::new("unit.group.atomic"),
            Group::Battery => TextKey::new("unit.group.battery"),
            Group::Binary => TextKey::new("unit.group.binary"),
            Group::Bits => TextKey::new("unit.group.bits"),
            Group::Calendar => TextKey::new("unit.group.calendar"),
            Group::Cgs => TextKey::new("unit.group.cgs"),
            Group::Common => TextKey::new("unit.group.common"),
            Group::Customary => TextKey::new("unit.group.customary"),
            Group::Decimal => TextKey::new("unit.group.decimal"),
            Group::Electrical => TextKey::new("unit.group.electrical"),
            Group::Explosive => TextKey::new("unit.group.explosive"),
            Group::Fun => TextKey::new("unit.group.fun"),
            Group::Gems => TextKey::new("unit.group.gems"),
            Group::Heat => TextKey::new("unit.group.heat"),
            Group::Historical => TextKey::new("unit.group.historical"),
            Group::Horsepower => TextKey::new("unit.group.horsepower"),
            Group::Imperial => TextKey::new("unit.group.imperial"),
            Group::Kitchen => TextKey::new("unit.group.kitchen"),
            Group::Legacy => TextKey::new("unit.group.legacy"),
            Group::Mechanical => TextKey::new("unit.group.mechanical"),
            Group::Medical => TextKey::new("unit.group.medical"),
            Group::Metric => TextKey::new("unit.group.metric"),
            Group::Military => TextKey::new("unit.group.military"),
            Group::Oven => TextKey::new("unit.group.oven"),
            Group::Physics => TextKey::new("unit.group.physics"),
            Group::Planck => TextKey::new("unit.group.planck"),
            Group::Rotation => TextKey::new("unit.group.rotation"),
            Group::Si => TextKey::new("unit.group.si"),
            Group::Small => TextKey::new("unit.group.small"),
            Group::Typography => TextKey::new("unit.group.typography"),
            Group::Weather => TextKey::new("unit.group.weather"),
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
