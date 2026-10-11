//! Every unit Start converts between: its kind, how many of the kind's base
//! unit it holds (and, for a temperature, how far its zero sits from the
//! base's), and the catalog line that says how an answer shows it and the
//! names it is typed as. The bases are the metre, the square metre, the
//! litre, the kilogram, the kelvin, the metre per second, the second, the
//! byte, the joule, the pascal and the degree. Data units are decimal (powers
//! of 1000) unless they hold a power of 1024, which makes them binary.

// -- Crate Imports --
use crate::locale::TextKey;
use Category::{Angle, Area, Data, Energy, Length, Mass, Pressure, Speed, Temperature, Time, Volume};

/// What a unit measures; units convert only within their kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Category {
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
}

/// One unit: its kind, its size in the kind's base unit, the offset of its
/// zero (`base = (value + offset) * factor`), and its catalog line.
#[derive(Clone, Copy, Debug)]
pub(super) struct Unit(Category, f64, f64, TextKey);

impl Unit {
    pub(super) fn category(&self) -> Category {
        self.0
    }

    /// `value` of this unit in the kind's base unit.
    pub(super) fn base_of(&self, value: f64) -> f64 {
        (value + self.2) * self.1
    }

    /// `base` of the kind's base unit in this unit.
    pub(super) fn value_of(&self, base: f64) -> f64 {
        base / self.1 - self.2
    }

    pub(super) fn line(&self) -> TextKey {
        self.3
    }

    /// Whether it is a binary data unit: a whole power of 1024 bytes.
    pub(super) fn is_binary(&self) -> bool {
        let bytes = self.1;
        self.0 == Category::Data
            && bytes >= KIBI
            && bytes.fract() == 0.0
            && (bytes as u64).is_power_of_two()
            && (bytes as u64).trailing_zeros() % 10 == 0
    }
}

const KIBI: f64 = 1024.0;
const MEBI: f64 = KIBI * KIBI;
const GIBI: f64 = MEBI * KIBI;
const TEBI: f64 = GIBI * KIBI;
const PEBI: f64 = TEBI * KIBI;

/// Every unit, by kind.
pub(super) const UNITS: [Unit; 94] = [
    Unit(Length, 0.001, 0.0, TextKey::new("unit.mm")),
    Unit(Length, 0.01, 0.0, TextKey::new("unit.cm")),
    Unit(Length, 1.0, 0.0, TextKey::new("unit.m")),
    Unit(Length, 1000.0, 0.0, TextKey::new("unit.km")),
    Unit(Length, 0.0254, 0.0, TextKey::new("unit.in")),
    Unit(Length, 0.3048, 0.0, TextKey::new("unit.ft")),
    Unit(Length, 0.9144, 0.0, TextKey::new("unit.yd")),
    Unit(Length, 1609.344, 0.0, TextKey::new("unit.mi")),
    Unit(Length, 1852.0, 0.0, TextKey::new("unit.nmi")),
    Unit(Area, 1e-6, 0.0, TextKey::new("unit.mm2")),
    Unit(Area, 1e-4, 0.0, TextKey::new("unit.cm2")),
    Unit(Area, 1.0, 0.0, TextKey::new("unit.m2")),
    Unit(Area, 1e4, 0.0, TextKey::new("unit.ha")),
    Unit(Area, 1e6, 0.0, TextKey::new("unit.km2")),
    Unit(Area, 0.00064516, 0.0, TextKey::new("unit.in2")),
    Unit(Area, 0.09290304, 0.0, TextKey::new("unit.ft2")),
    Unit(Area, 0.83612736, 0.0, TextKey::new("unit.yd2")),
    Unit(Area, 4046.8564224, 0.0, TextKey::new("unit.acre")),
    Unit(Area, 2589988.110336, 0.0, TextKey::new("unit.mi2")),
    Unit(Volume, 0.001, 0.0, TextKey::new("unit.ml")),
    Unit(Volume, 0.01, 0.0, TextKey::new("unit.cl")),
    Unit(Volume, 0.1, 0.0, TextKey::new("unit.dl")),
    Unit(Volume, 1.0, 0.0, TextKey::new("unit.l")),
    Unit(Volume, 0.001, 0.0, TextKey::new("unit.cm3")),
    Unit(Volume, 1000.0, 0.0, TextKey::new("unit.m3")),
    Unit(Volume, 0.00492892159375, 0.0, TextKey::new("unit.tsp")),
    Unit(Volume, 0.01478676478125, 0.0, TextKey::new("unit.tbsp")),
    Unit(Volume, 0.2365882365, 0.0, TextKey::new("unit.cup")),
    Unit(Volume, 0.0295735295625, 0.0, TextKey::new("unit.floz_us")),
    Unit(Volume, 0.0284130625, 0.0, TextKey::new("unit.floz_uk")),
    Unit(Volume, 0.473176473, 0.0, TextKey::new("unit.pt_us")),
    Unit(Volume, 0.56826125, 0.0, TextKey::new("unit.pt_uk")),
    Unit(Volume, 0.946352946, 0.0, TextKey::new("unit.qt")),
    Unit(Volume, 3.785411784, 0.0, TextKey::new("unit.gal_us")),
    Unit(Volume, 4.54609, 0.0, TextKey::new("unit.gal_uk")),
    Unit(Mass, 1e-6, 0.0, TextKey::new("unit.mg")),
    Unit(Mass, 0.001, 0.0, TextKey::new("unit.g")),
    Unit(Mass, 1.0, 0.0, TextKey::new("unit.kg")),
    Unit(Mass, 1000.0, 0.0, TextKey::new("unit.t")),
    Unit(Mass, 907.18474, 0.0, TextKey::new("unit.ton_us")),
    Unit(Mass, 1016.0469088, 0.0, TextKey::new("unit.ton_uk")),
    Unit(Mass, 0.028349523125, 0.0, TextKey::new("unit.oz")),
    Unit(Mass, 0.45359237, 0.0, TextKey::new("unit.lb")),
    Unit(Mass, 6.35029318, 0.0, TextKey::new("unit.st")),
    Unit(Temperature, 1.0, 273.15, TextKey::new("unit.c")),
    Unit(Temperature, 5.0 / 9.0, 459.67, TextKey::new("unit.f")),
    Unit(Temperature, 1.0, 0.0, TextKey::new("unit.k")),
    Unit(Speed, 1.0, 0.0, TextKey::new("unit.mps")),
    Unit(Speed, 1.0 / 3.6, 0.0, TextKey::new("unit.kmh")),
    Unit(Speed, 0.44704, 0.0, TextKey::new("unit.mph")),
    Unit(Speed, 1852.0 / 3600.0, 0.0, TextKey::new("unit.kn")),
    Unit(Speed, 0.3048, 0.0, TextKey::new("unit.fps")),
    Unit(Time, 0.001, 0.0, TextKey::new("unit.ms")),
    Unit(Time, 1.0, 0.0, TextKey::new("unit.s")),
    Unit(Time, 60.0, 0.0, TextKey::new("unit.min")),
    Unit(Time, 3600.0, 0.0, TextKey::new("unit.h")),
    Unit(Time, 86400.0, 0.0, TextKey::new("unit.d")),
    Unit(Time, 604800.0, 0.0, TextKey::new("unit.wk")),
    Unit(Data, 1.0, 0.0, TextKey::new("unit.byte")),
    Unit(Data, 1e3, 0.0, TextKey::new("unit.kb")),
    Unit(Data, 1e6, 0.0, TextKey::new("unit.mb")),
    Unit(Data, 1e9, 0.0, TextKey::new("unit.gb")),
    Unit(Data, 1e12, 0.0, TextKey::new("unit.tb")),
    Unit(Data, 1e15, 0.0, TextKey::new("unit.pb")),
    Unit(Data, KIBI, 0.0, TextKey::new("unit.kib")),
    Unit(Data, MEBI, 0.0, TextKey::new("unit.mib")),
    Unit(Data, GIBI, 0.0, TextKey::new("unit.gib")),
    Unit(Data, TEBI, 0.0, TextKey::new("unit.tib")),
    Unit(Data, PEBI, 0.0, TextKey::new("unit.pib")),
    Unit(Data, 0.125, 0.0, TextKey::new("unit.bit")),
    Unit(Data, 125.0, 0.0, TextKey::new("unit.kbit")),
    Unit(Data, 125_000.0, 0.0, TextKey::new("unit.mbit")),
    Unit(Data, 1.25e8, 0.0, TextKey::new("unit.gbit")),
    Unit(Energy, 1.0, 0.0, TextKey::new("unit.j")),
    Unit(Energy, 1000.0, 0.0, TextKey::new("unit.kj")),
    Unit(Energy, 4.184, 0.0, TextKey::new("unit.cal")),
    Unit(Energy, 4184.0, 0.0, TextKey::new("unit.kcal")),
    Unit(Energy, 3600.0, 0.0, TextKey::new("unit.wh")),
    Unit(Energy, 3.6e6, 0.0, TextKey::new("unit.kwh")),
    Unit(Energy, 1055.05585262, 0.0, TextKey::new("unit.btu")),
    Unit(Pressure, 1.0, 0.0, TextKey::new("unit.pa")),
    Unit(Pressure, 100.0, 0.0, TextKey::new("unit.hpa")),
    Unit(Pressure, 1000.0, 0.0, TextKey::new("unit.kpa")),
    Unit(Pressure, 1e5, 0.0, TextKey::new("unit.bar")),
    Unit(Pressure, 100.0, 0.0, TextKey::new("unit.mbar")),
    Unit(Pressure, 101_325.0, 0.0, TextKey::new("unit.atm")),
    Unit(Pressure, 6894.757293168, 0.0, TextKey::new("unit.psi")),
    Unit(Pressure, 133.322387415, 0.0, TextKey::new("unit.mmhg")),
    Unit(Angle, 1.0, 0.0, TextKey::new("unit.deg")),
    Unit(Angle, 180.0 / std::f64::consts::PI, 0.0, TextKey::new("unit.rad")),
    Unit(Angle, 0.9, 0.0, TextKey::new("unit.gon")),
    Unit(Angle, 360.0, 0.0, TextKey::new("unit.turn")),
    Unit(Angle, 1.0 / 60.0, 0.0, TextKey::new("unit.arcmin")),
    Unit(Angle, 1.0 / 3600.0, 0.0, TextKey::new("unit.arcsec")),
];
