//! The mass and temperature units: each one's kind, group, size in the kind's base unit and flags, with the
//! catalog keys of its line, its name and its tooltip.

// -- Crate Imports --
use crate::locale::TextKey;

// -- Local Imports --
use super::{noted, unit, APPROXIMATE, CONVENTION, GAS_MARKS, HISTORICAL, LEGACY, Unit};
use super::kinds::Category::{Mass, Temperature};
use super::kinds::Conv::{Affine, Linear, Table};
use super::kinds::Group::{Absolute, Astronomy, Atomic, Gems, Historical, Oven, Planck, Si, Ungrouped};

/// The mass units.
pub(super) const MASS: &[Unit] = &[
    unit(Mass, Ungrouped, Linear(1e-6), LEGACY, TextKey::new("unit.mg"), TextKey::new("unit.name.mg"), TextKey::new("unit.plural.mg")),
    unit(Mass, Ungrouped, Linear(0.001), LEGACY, TextKey::new("unit.g"), TextKey::new("unit.name.g"), TextKey::new("unit.plural.g")),
    unit(Mass, Ungrouped, Linear(1.0), LEGACY, TextKey::new("unit.kg"), TextKey::new("unit.name.kg"), TextKey::new("unit.plural.kg")),
    unit(Mass, Ungrouped, Linear(1000.0), LEGACY, TextKey::new("unit.t"), TextKey::new("unit.name.t"), TextKey::new("unit.plural.t")),
    unit(Mass, Ungrouped, Linear(907.18474), LEGACY, TextKey::new("unit.ton_us"), TextKey::new("unit.name.ton_us"), TextKey::new("unit.plural.ton_us")),
    unit(Mass, Ungrouped, Linear(1016.0469088), LEGACY, TextKey::new("unit.ton_uk"), TextKey::new("unit.name.ton_uk"), TextKey::new("unit.plural.ton_uk")),
    unit(Mass, Ungrouped, Linear(0.028349523125), LEGACY, TextKey::new("unit.oz"), TextKey::new("unit.name.oz"), TextKey::new("unit.plural.oz")),
    unit(Mass, Ungrouped, Linear(0.45359237), LEGACY, TextKey::new("unit.lb"), TextKey::new("unit.name.lb"), TextKey::new("unit.plural.lb")),
    unit(Mass, Ungrouped, Linear(6.35029318), LEGACY, TextKey::new("unit.st"), TextKey::new("unit.name.st"), TextKey::new("unit.plural.st")),
    unit(Mass, Si, Linear(1e-9), 0, TextKey::new("unit.ug"), TextKey::new("unit.name.ug"), TextKey::new("unit.plural.ug")),
    noted(Mass, Gems, Linear(2e-4), 0, TextKey::new("unit.carat"), TextKey::new("unit.name.carat"), TextKey::new("unit.plural.carat"), TextKey::new("unit.tip.carat")),
    noted(Mass, Historical, Linear(6.479891e-5), HISTORICAL, TextKey::new("unit.grain"), TextKey::new("unit.name.grain"), TextKey::new("unit.plural.grain"), TextKey::new("unit.tip.grain")),
    noted(Mass, Historical, Linear(0.00155517384), HISTORICAL, TextKey::new("unit.pennyweight"), TextKey::new("unit.name.pennyweight"), TextKey::new("unit.plural.pennyweight"), TextKey::new("unit.tip.pennyweight")),
    noted(Mass, Historical, Linear(0.0311034768), 0, TextKey::new("unit.troy_oz"), TextKey::new("unit.name.troy_oz"), TextKey::new("unit.plural.troy_oz"), TextKey::new("unit.tip.troy_oz")),
    noted(Mass, Historical, Linear(4.4482216152605 / 0.3048), HISTORICAL, TextKey::new("unit.slug"), TextKey::new("unit.name.slug"), TextKey::new("unit.plural.slug"), TextKey::new("unit.tip.slug")),
    noted(Mass, Atomic, Linear(1.6605390666e-27), APPROXIMATE, TextKey::new("unit.dalton"), TextKey::new("unit.name.dalton"), TextKey::new("unit.plural.dalton"), TextKey::new("unit.tip.dalton")),
    noted(Mass, Atomic, Linear(1.602176634e-19 / 89_875_517_873_681_764.0), 0, TextKey::new("unit.ev_c2"), TextKey::new("unit.name.ev_c2"), TextKey::new("unit.plural.ev_c2"), TextKey::new("unit.tip.ev_c2")),
    noted(Mass, Planck, Linear(2.176434e-8), APPROXIMATE, TextKey::new("unit.planck_mass"), TextKey::new("unit.name.planck_mass"), TextKey::new("unit.plural.planck_mass"), TextKey::new("unit.tip.planck_mass")),
    noted(Mass, Astronomy, Linear(5.9722e24), APPROXIMATE | CONVENTION, TextKey::new("unit.earth_mass"), TextKey::new("unit.name.earth_mass"), TextKey::new("unit.plural.earth_mass"), TextKey::new("unit.tip.earth_mass")),
    noted(Mass, Astronomy, Linear(1.89813e27), APPROXIMATE | CONVENTION, TextKey::new("unit.jupiter_mass"), TextKey::new("unit.name.jupiter_mass"), TextKey::new("unit.plural.jupiter_mass"), TextKey::new("unit.tip.jupiter_mass")),
    noted(Mass, Astronomy, Linear(1.98841e30), APPROXIMATE | CONVENTION, TextKey::new("unit.sun_mass"), TextKey::new("unit.name.sun_mass"), TextKey::new("unit.plural.sun_mass"), TextKey::new("unit.tip.sun_mass")),
];

/// The temperature units.
pub(super) const TEMPERATURE: &[Unit] = &[
    unit(Temperature, Ungrouped, Affine { factor: 1.0, offset: 273.15 }, LEGACY, TextKey::new("unit.c"), TextKey::new("unit.name.c"), TextKey::new("unit.plural.c")),
    unit(Temperature, Ungrouped, Affine { factor: 5.0 / 9.0, offset: 459.67 }, LEGACY, TextKey::new("unit.f"), TextKey::new("unit.name.f"), TextKey::new("unit.plural.f")),
    unit(Temperature, Ungrouped, Affine { factor: 1.0, offset: 0.0 }, LEGACY, TextKey::new("unit.k"), TextKey::new("unit.name.k"), TextKey::new("unit.plural.k")),
    noted(Temperature, Absolute, Affine { factor: 5.0 / 9.0, offset: 0.0 }, 0, TextKey::new("unit.rankine"), TextKey::new("unit.name.rankine"), TextKey::new("unit.plural.rankine"), TextKey::new("unit.tip.rankine")),
    noted(Temperature, Historical, Affine { factor: 1.25, offset: 273.15 / 1.25 }, HISTORICAL, TextKey::new("unit.reaumur"), TextKey::new("unit.name.reaumur"), TextKey::new("unit.plural.reaumur"), TextKey::new("unit.tip.reaumur")),
    noted(Temperature, Historical, Affine { factor: 40.0 / 21.0, offset: 135.90375 }, HISTORICAL, TextKey::new("unit.romer"), TextKey::new("unit.name.romer"), TextKey::new("unit.plural.romer"), TextKey::new("unit.tip.romer")),
    noted(Temperature, Historical, Affine { factor: 100.0 / 33.0, offset: 90.1395 }, HISTORICAL, TextKey::new("unit.newton_t"), TextKey::new("unit.name.newton_t"), TextKey::new("unit.plural.newton_t"), TextKey::new("unit.tip.newton_t")),
    noted(Temperature, Historical, Affine { factor: -2.0 / 3.0, offset: -559.725 }, HISTORICAL, TextKey::new("unit.delisle"), TextKey::new("unit.name.delisle"), TextKey::new("unit.plural.delisle"), TextKey::new("unit.tip.delisle")),
    noted(Temperature, Historical, Affine { factor: 650.0 / 9.0, offset: (1077.0 + 459.67) / 130.0 }, HISTORICAL | APPROXIMATE, TextKey::new("unit.wedgwood"), TextKey::new("unit.name.wedgwood"), TextKey::new("unit.plural.wedgwood"), TextKey::new("unit.tip.wedgwood")),
    noted(Temperature, Planck, Linear(1.416784e32), APPROXIMATE, TextKey::new("unit.planck_temp"), TextKey::new("unit.name.planck_temp"), TextKey::new("unit.plural.planck_temp"), TextKey::new("unit.tip.planck_temp")),
    noted(Temperature, Oven, Table(&GAS_MARKS), CONVENTION, TextKey::new("unit.gas_mark"), TextKey::new("unit.name.gas_mark"), TextKey::new("unit.plural.gas_mark"), TextKey::new("unit.tip.gas_mark")),
];
