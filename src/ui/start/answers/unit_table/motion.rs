//! The speed, time, frequency and fuel economy units: each one's kind, group, size in the kind's base unit and flags, with the
//! catalog keys of its line, its name and its tooltip.

// -- Crate Imports --
use crate::locale::TextKey;

// -- Local Imports --
use super::{noted, unit, APPROXIMATE, CONVENTION, HISTORICAL, LEGACY, Unit};
use super::kinds::Category::{Frequency, FuelEconomy, Speed, Time};
use super::kinds::Conv::{Inverse, Linear};
use super::kinds::Group::{Astronomy, Calendar, Customary, Fun, Metric, Physics, Planck, Rotation, Si, Ungrouped};

/// The speed units.
pub(super) const SPEED: &[Unit] = &[
    unit(Speed, Ungrouped, Linear(1.0), LEGACY, TextKey::new("unit.mps"), TextKey::new("unit.name.mps"), TextKey::new("unit.plural.mps")),
    unit(Speed, Ungrouped, Linear(1.0 / 3.6), LEGACY, TextKey::new("unit.kmh"), TextKey::new("unit.name.kmh"), TextKey::new("unit.plural.kmh")),
    unit(Speed, Ungrouped, Linear(0.44704), LEGACY, TextKey::new("unit.mph"), TextKey::new("unit.name.mph"), TextKey::new("unit.plural.mph")),
    unit(Speed, Ungrouped, Linear(1852.0 / 3600.0), LEGACY, TextKey::new("unit.kn"), TextKey::new("unit.name.kn"), TextKey::new("unit.plural.kn")),
    unit(Speed, Ungrouped, Linear(0.3048), LEGACY, TextKey::new("unit.fps"), TextKey::new("unit.name.fps"), TextKey::new("unit.plural.fps")),
    unit(Speed, Si, Linear(1000.0), 0, TextKey::new("unit.kms"), TextKey::new("unit.name.kms"), TextKey::new("unit.plural.kms")),
    noted(Speed, Fun, Linear(340.294), APPROXIMATE | CONVENTION, TextKey::new("unit.mach"), TextKey::new("unit.name.mach"), TextKey::new("unit.plural.mach"), TextKey::new("unit.tip.mach")),
    noted(Speed, Physics, Linear(299_792_458.0), 0, TextKey::new("unit.c_light"), TextKey::new("unit.name.c_light"), TextKey::new("unit.plural.c_light"), TextKey::new("unit.tip.c_light")),
    noted(Speed, Fun, Linear(201.168 / 1_209_600.0), CONVENTION, TextKey::new("unit.fur_fortnight"), TextKey::new("unit.name.fur_fortnight"), TextKey::new("unit.plural.fur_fortnight"), TextKey::new("unit.tip.fur_fortnight")),
];

/// The time units.
pub(super) const TIME: &[Unit] = &[
    unit(Time, Ungrouped, Linear(0.001), LEGACY, TextKey::new("unit.ms"), TextKey::new("unit.name.ms"), TextKey::new("unit.plural.ms")),
    unit(Time, Ungrouped, Linear(1.0), LEGACY, TextKey::new("unit.s"), TextKey::new("unit.name.s"), TextKey::new("unit.plural.s")),
    unit(Time, Ungrouped, Linear(60.0), LEGACY, TextKey::new("unit.min"), TextKey::new("unit.name.min"), TextKey::new("unit.plural.min")),
    unit(Time, Ungrouped, Linear(3600.0), LEGACY, TextKey::new("unit.h"), TextKey::new("unit.name.h"), TextKey::new("unit.plural.h")),
    unit(Time, Ungrouped, Linear(86400.0), LEGACY, TextKey::new("unit.d"), TextKey::new("unit.name.d"), TextKey::new("unit.plural.d")),
    unit(Time, Ungrouped, Linear(604800.0), LEGACY, TextKey::new("unit.wk"), TextKey::new("unit.name.wk"), TextKey::new("unit.plural.wk")),
    unit(Time, Si, Linear(1e-9), 0, TextKey::new("unit.ns"), TextKey::new("unit.name.ns"), TextKey::new("unit.plural.ns")),
    unit(Time, Si, Linear(1e-6), 0, TextKey::new("unit.us"), TextKey::new("unit.name.us"), TextKey::new("unit.plural.us")),
    noted(Time, Fun, Linear(1.0 / 60.0), CONVENTION, TextKey::new("unit.jiffy"), TextKey::new("unit.name.jiffy"), TextKey::new("unit.plural.jiffy"), TextKey::new("unit.tip.jiffy")),
    noted(Time, Fun, Linear(1e-8), HISTORICAL, TextKey::new("unit.shake"), TextKey::new("unit.name.shake"), TextKey::new("unit.plural.shake"), TextKey::new("unit.tip.shake")),
    noted(Time, Astronomy, Linear(86164.0905), APPROXIMATE, TextKey::new("unit.sidereal_day"), TextKey::new("unit.name.sidereal_day"), TextKey::new("unit.plural.sidereal_day"), TextKey::new("unit.tip.sidereal_day")),
    noted(Time, Planck, Linear(5.391247e-44), APPROXIMATE, TextKey::new("unit.planck_time"), TextKey::new("unit.name.planck_time"), TextKey::new("unit.plural.planck_time"), TextKey::new("unit.tip.planck_time")),
    noted(Time, Calendar, Linear(1_209_600.0), 0, TextKey::new("unit.fortnight"), TextKey::new("unit.name.fortnight"), TextKey::new("unit.plural.fortnight"), TextKey::new("unit.tip.fortnight")),
    noted(Time, Calendar, Linear(2_629_746.0), CONVENTION, TextKey::new("unit.month"), TextKey::new("unit.name.month"), TextKey::new("unit.plural.month"), TextKey::new("unit.tip.month")),
    noted(Time, Calendar, Linear(31_556_952.0), CONVENTION, TextKey::new("unit.year"), TextKey::new("unit.name.year"), TextKey::new("unit.plural.year"), TextKey::new("unit.tip.year")),
    noted(Time, Calendar, Linear(31_557_600.0), CONVENTION, TextKey::new("unit.year_julian"), TextKey::new("unit.name.year_julian"), TextKey::new("unit.plural.year_julian"), TextKey::new("unit.tip.year_julian")),
    noted(Time, Calendar, Linear(315_569_520.0), CONVENTION, TextKey::new("unit.decade"), TextKey::new("unit.name.decade"), TextKey::new("unit.plural.decade"), TextKey::new("unit.tip.decade")),
    noted(Time, Calendar, Linear(3_155_695_200.0), CONVENTION, TextKey::new("unit.century"), TextKey::new("unit.name.century"), TextKey::new("unit.plural.century"), TextKey::new("unit.tip.century")),
    noted(Time, Calendar, Linear(31_556_952_000.0), CONVENTION, TextKey::new("unit.millennium"), TextKey::new("unit.name.millennium"), TextKey::new("unit.plural.millennium"), TextKey::new("unit.tip.millennium")),
];

/// The frequency units.
pub(super) const FREQUENCY: &[Unit] = &[
    unit(Frequency, Si, Linear(1.0), 0, TextKey::new("unit.hz"), TextKey::new("unit.name.hz"), TextKey::new("unit.plural.hz")),
    unit(Frequency, Si, Linear(1e3), 0, TextKey::new("unit.khz"), TextKey::new("unit.name.khz"), TextKey::new("unit.plural.khz")),
    unit(Frequency, Si, Linear(1e6), 0, TextKey::new("unit.mhz"), TextKey::new("unit.name.mhz"), TextKey::new("unit.plural.mhz")),
    unit(Frequency, Si, Linear(1e9), 0, TextKey::new("unit.ghz"), TextKey::new("unit.name.ghz"), TextKey::new("unit.plural.ghz")),
    unit(Frequency, Si, Linear(1e12), 0, TextKey::new("unit.thz"), TextKey::new("unit.name.thz"), TextKey::new("unit.plural.thz")),
    noted(Frequency, Rotation, Linear(1.0 / 60.0), 0, TextKey::new("unit.rpm"), TextKey::new("unit.name.rpm"), TextKey::new("unit.plural.rpm"), TextKey::new("unit.tip.rpm")),
    noted(Frequency, Rotation, Linear(1.0 / 60.0), 0, TextKey::new("unit.bpm"), TextKey::new("unit.name.bpm"), TextKey::new("unit.plural.bpm"), TextKey::new("unit.tip.bpm")),
];

/// The fuel economy units.
pub(super) const FUEL_ECONOMY: &[Unit] = &[
    unit(FuelEconomy, Metric, Linear(1.0), 0, TextKey::new("unit.kml"), TextKey::new("unit.name.kml"), TextKey::new("unit.plural.kml")),
    noted(FuelEconomy, Metric, Inverse { k: 100.0, factor: 1.0 }, 0, TextKey::new("unit.l100"), TextKey::new("unit.name.l100"), TextKey::new("unit.plural.l100"), TextKey::new("unit.tip.l100")),
    noted(FuelEconomy, Customary, Linear(1.609344 / 3.785411784), 0, TextKey::new("unit.mpg_us"), TextKey::new("unit.name.mpg_us"), TextKey::new("unit.plural.mpg_us"), TextKey::new("unit.tip.mpg_us")),
    noted(FuelEconomy, Customary, Linear(1.609344 / 4.54609), 0, TextKey::new("unit.mpg_uk"), TextKey::new("unit.name.mpg_uk"), TextKey::new("unit.plural.mpg_uk"), TextKey::new("unit.tip.mpg_uk")),
];
