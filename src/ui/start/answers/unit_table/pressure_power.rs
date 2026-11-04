//! The pressure, angle, power and force units: each one's kind, group, size in the kind's base unit and flags, with the
//! catalog keys of its line, its name and its tooltip.

// -- Crate Imports --
use crate::locale::TextKey;

// -- Local Imports --
use super::{noted, unit, APPROXIMATE, CONVENTION, HISTORICAL, LEGACY, Unit};
use super::kinds::Category::{Angle, Force, Power, Pressure};
use super::kinds::Conv::{Linear};
use super::kinds::Group::{Cgs, Customary, Heat, Historical, Horsepower, Medical, Military, Planck, Si, Ungrouped, Weather};

/// The pressure units.
pub(super) const PRESSURE: &[Unit] = &[
    unit(Pressure, Ungrouped, Linear(1.0), LEGACY, TextKey::new("unit.pa"), TextKey::new("unit.name.pa"), TextKey::new("unit.plural.pa")),
    unit(Pressure, Ungrouped, Linear(100.0), LEGACY, TextKey::new("unit.hpa"), TextKey::new("unit.name.hpa"), TextKey::new("unit.plural.hpa")),
    unit(Pressure, Ungrouped, Linear(1000.0), LEGACY, TextKey::new("unit.kpa"), TextKey::new("unit.name.kpa"), TextKey::new("unit.plural.kpa")),
    unit(Pressure, Ungrouped, Linear(1e5), LEGACY, TextKey::new("unit.bar"), TextKey::new("unit.name.bar"), TextKey::new("unit.plural.bar")),
    unit(Pressure, Ungrouped, Linear(100.0), LEGACY, TextKey::new("unit.mbar"), TextKey::new("unit.name.mbar"), TextKey::new("unit.plural.mbar")),
    unit(Pressure, Ungrouped, Linear(101_325.0), LEGACY, TextKey::new("unit.atm"), TextKey::new("unit.name.atm"), TextKey::new("unit.plural.atm")),
    unit(Pressure, Ungrouped, Linear(6894.757293168), LEGACY, TextKey::new("unit.psi"), TextKey::new("unit.name.psi"), TextKey::new("unit.plural.psi")),
    unit(Pressure, Ungrouped, Linear(133.322387415), LEGACY, TextKey::new("unit.mmhg"), TextKey::new("unit.name.mmhg"), TextKey::new("unit.plural.mmhg")),
    unit(Pressure, Si, Linear(1e6), 0, TextKey::new("unit.mpa"), TextKey::new("unit.name.mpa"), TextKey::new("unit.plural.mpa")),
    unit(Pressure, Customary, Linear(6_894_757.293168), 0, TextKey::new("unit.ksi"), TextKey::new("unit.name.ksi"), TextKey::new("unit.plural.ksi")),
    noted(Pressure, Medical, Linear(101_325.0 / 760.0), 0, TextKey::new("unit.torr"), TextKey::new("unit.name.torr"), TextKey::new("unit.plural.torr"), TextKey::new("unit.tip.torr")),
    noted(Pressure, Weather, Linear(3386.389), APPROXIMATE | CONVENTION, TextKey::new("unit.inhg"), TextKey::new("unit.name.inhg"), TextKey::new("unit.plural.inhg"), TextKey::new("unit.tip.inhg")),
    noted(Pressure, Weather, Linear(249.08891), CONVENTION, TextKey::new("unit.inh2o"), TextKey::new("unit.name.inh2o"), TextKey::new("unit.plural.inh2o"), TextKey::new("unit.tip.inh2o")),
    noted(Pressure, Medical, Linear(98.0665), CONVENTION, TextKey::new("unit.cmh2o"), TextKey::new("unit.name.cmh2o"), TextKey::new("unit.plural.cmh2o"), TextKey::new("unit.tip.cmh2o")),
    noted(Pressure, Customary, Linear(98_066.5), 0, TextKey::new("unit.at"), TextKey::new("unit.name.at"), TextKey::new("unit.plural.at"), TextKey::new("unit.tip.at")),
];

/// The angle units.
pub(super) const ANGLE: &[Unit] = &[
    unit(Angle, Ungrouped, Linear(1.0), LEGACY, TextKey::new("unit.deg"), TextKey::new("unit.name.deg"), TextKey::new("unit.plural.deg")),
    unit(Angle, Ungrouped, Linear(180.0 / std::f64::consts::PI), LEGACY, TextKey::new("unit.rad"), TextKey::new("unit.name.rad"), TextKey::new("unit.plural.rad")),
    unit(Angle, Ungrouped, Linear(0.9), LEGACY, TextKey::new("unit.gon"), TextKey::new("unit.name.gon"), TextKey::new("unit.plural.gon")),
    unit(Angle, Ungrouped, Linear(360.0), LEGACY, TextKey::new("unit.turn"), TextKey::new("unit.name.turn"), TextKey::new("unit.plural.turn")),
    unit(Angle, Ungrouped, Linear(1.0 / 60.0), LEGACY, TextKey::new("unit.arcmin"), TextKey::new("unit.name.arcmin"), TextKey::new("unit.plural.arcmin")),
    unit(Angle, Ungrouped, Linear(1.0 / 3600.0), LEGACY, TextKey::new("unit.arcsec"), TextKey::new("unit.name.arcsec"), TextKey::new("unit.plural.arcsec")),
    unit(Angle, Si, Linear(180.0 / std::f64::consts::PI / 1000.0), 0, TextKey::new("unit.mrad"), TextKey::new("unit.name.mrad"), TextKey::new("unit.plural.mrad")),
    noted(Angle, Military, Linear(360.0 / 6400.0), CONVENTION, TextKey::new("unit.mil_nato"), TextKey::new("unit.name.mil_nato"), TextKey::new("unit.plural.mil_nato"), TextKey::new("unit.tip.mil_nato")),
];

/// The power units.
pub(super) const POWER: &[Unit] = &[
    unit(Power, Si, Linear(1e-3), 0, TextKey::new("unit.milliwatt"), TextKey::new("unit.name.milliwatt"), TextKey::new("unit.plural.milliwatt")),
    unit(Power, Si, Linear(1.0), 0, TextKey::new("unit.w"), TextKey::new("unit.name.w"), TextKey::new("unit.plural.w")),
    unit(Power, Si, Linear(1e3), 0, TextKey::new("unit.kw"), TextKey::new("unit.name.kw"), TextKey::new("unit.plural.kw")),
    unit(Power, Si, Linear(1e6), 0, TextKey::new("unit.megawatt"), TextKey::new("unit.name.megawatt"), TextKey::new("unit.plural.megawatt")),
    unit(Power, Si, Linear(1e9), 0, TextKey::new("unit.gw"), TextKey::new("unit.name.gw"), TextKey::new("unit.plural.gw")),
    noted(Power, Horsepower, Linear(745.6998715822702), CONVENTION, TextKey::new("unit.hp"), TextKey::new("unit.name.hp"), TextKey::new("unit.plural.hp"), TextKey::new("unit.tip.hp")),
    noted(Power, Horsepower, Linear(735.49875), CONVENTION, TextKey::new("unit.hp_metric"), TextKey::new("unit.name.hp_metric"), TextKey::new("unit.plural.hp_metric"), TextKey::new("unit.tip.hp_metric")),
    noted(Power, Horsepower, Linear(746.0), CONVENTION, TextKey::new("unit.hp_elec"), TextKey::new("unit.name.hp_elec"), TextKey::new("unit.plural.hp_elec"), TextKey::new("unit.tip.hp_elec")),
    unit(Power, Heat, Linear(1055.05585262 / 3600.0), 0, TextKey::new("unit.btuh"), TextKey::new("unit.name.btuh"), TextKey::new("unit.plural.btuh")),
    noted(Power, Heat, Linear(3516.8528420666667), CONVENTION, TextKey::new("unit.tr"), TextKey::new("unit.name.tr"), TextKey::new("unit.plural.tr"), TextKey::new("unit.tip.tr")),
];

/// The force units.
pub(super) const FORCE: &[Unit] = &[
    unit(Force, Si, Linear(1.0), 0, TextKey::new("unit.newton"), TextKey::new("unit.name.newton"), TextKey::new("unit.plural.newton")),
    unit(Force, Si, Linear(1e3), 0, TextKey::new("unit.kilonewton"), TextKey::new("unit.name.kilonewton"), TextKey::new("unit.plural.kilonewton")),
    noted(Force, Customary, Linear(9.80665), 0, TextKey::new("unit.kgf"), TextKey::new("unit.name.kgf"), TextKey::new("unit.plural.kgf"), TextKey::new("unit.tip.kgf")),
    noted(Force, Customary, Linear(4.4482216152605), 0, TextKey::new("unit.lbf"), TextKey::new("unit.name.lbf"), TextKey::new("unit.plural.lbf"), TextKey::new("unit.tip.lbf")),
    noted(Force, Cgs, Linear(1e-5), HISTORICAL, TextKey::new("unit.dyne"), TextKey::new("unit.name.dyne"), TextKey::new("unit.plural.dyne"), TextKey::new("unit.tip.dyne")),
    noted(Force, Historical, Linear(0.138254954376), HISTORICAL, TextKey::new("unit.poundal"), TextKey::new("unit.name.poundal"), TextKey::new("unit.plural.poundal"), TextKey::new("unit.tip.poundal")),
    noted(Force, Customary, Linear(4448.2216152605), 0, TextKey::new("unit.kip"), TextKey::new("unit.name.kip"), TextKey::new("unit.plural.kip"), TextKey::new("unit.tip.kip")),
    noted(Force, Planck, Linear(1.210256e44), APPROXIMATE, TextKey::new("unit.planck_force"), TextKey::new("unit.name.planck_force"), TextKey::new("unit.plural.planck_force"), TextKey::new("unit.tip.planck_force")),
];
