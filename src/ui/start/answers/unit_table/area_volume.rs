//! The area and volume units: each one's kind, group, size in the kind's base unit and flags, with the
//! catalog keys of its line, its name and its tooltip.

// -- Crate Imports --
use crate::locale::TextKey;

// -- Local Imports --
use super::{noted, unit, APPROXIMATE, CONVENTION, HISTORICAL, LEGACY, Unit};
use super::kinds::Category::{Area, Volume};
use super::kinds::Conv::{Linear};
use super::kinds::Group::{Customary, Fun, Historical, Kitchen, Metric, Si, Small, Ungrouped};

/// The area units.
pub(super) const AREA: &[Unit] = &[
    unit(Area, Ungrouped, Linear(1e-6), LEGACY, TextKey::new("unit.mm2"), TextKey::new("unit.name.mm2"), TextKey::new("unit.plural.mm2")),
    unit(Area, Ungrouped, Linear(1e-4), LEGACY, TextKey::new("unit.cm2"), TextKey::new("unit.name.cm2"), TextKey::new("unit.plural.cm2")),
    unit(Area, Ungrouped, Linear(1.0), LEGACY, TextKey::new("unit.m2"), TextKey::new("unit.name.m2"), TextKey::new("unit.plural.m2")),
    unit(Area, Ungrouped, Linear(1e4), LEGACY, TextKey::new("unit.ha"), TextKey::new("unit.name.ha"), TextKey::new("unit.plural.ha")),
    unit(Area, Ungrouped, Linear(1e6), LEGACY, TextKey::new("unit.km2"), TextKey::new("unit.name.km2"), TextKey::new("unit.plural.km2")),
    unit(Area, Ungrouped, Linear(0.00064516), LEGACY, TextKey::new("unit.in2"), TextKey::new("unit.name.in2"), TextKey::new("unit.plural.in2")),
    unit(Area, Ungrouped, Linear(0.09290304), LEGACY, TextKey::new("unit.ft2"), TextKey::new("unit.name.ft2"), TextKey::new("unit.plural.ft2")),
    unit(Area, Ungrouped, Linear(0.83612736), LEGACY, TextKey::new("unit.yd2"), TextKey::new("unit.name.yd2"), TextKey::new("unit.plural.yd2")),
    unit(Area, Ungrouped, Linear(4046.8564224), LEGACY, TextKey::new("unit.acre"), TextKey::new("unit.name.acre"), TextKey::new("unit.plural.acre")),
    unit(Area, Ungrouped, Linear(2589988.110336), LEGACY, TextKey::new("unit.mi2"), TextKey::new("unit.name.mi2"), TextKey::new("unit.plural.mi2")),
    unit(Area, Metric, Linear(100.0), 0, TextKey::new("unit.are"), TextKey::new("unit.name.are"), TextKey::new("unit.plural.are")),
    noted(Area, Historical, Linear(1011.7141056), HISTORICAL, TextKey::new("unit.rood"), TextKey::new("unit.name.rood"), TextKey::new("unit.plural.rood"), TextKey::new("unit.tip.rood")),
    noted(Area, Small, Linear(1e-28), 0, TextKey::new("unit.barn"), TextKey::new("unit.name.barn"), TextKey::new("unit.plural.barn"), TextKey::new("unit.tip.barn")),
    noted(Area, Small, Linear(1e-52), HISTORICAL, TextKey::new("unit.shed"), TextKey::new("unit.name.shed"), TextKey::new("unit.plural.shed"), TextKey::new("unit.tip.shed")),
    noted(Area, Fun, Linear(5351.215104), CONVENTION, TextKey::new("unit.fb_field_us_area"), TextKey::new("unit.name.fb_field_us_area"), TextKey::new("unit.plural.fb_field_us_area"), TextKey::new("unit.tip.fb_field_us_area")),
    noted(Area, Fun, Linear(7140.0), CONVENTION, TextKey::new("unit.fb_pitch_fifa_area"), TextKey::new("unit.name.fb_pitch_fifa_area"), TextKey::new("unit.plural.fb_pitch_fifa_area"), TextKey::new("unit.tip.fb_pitch_fifa_area")),
];

/// The volume units.
pub(super) const VOLUME: &[Unit] = &[
    unit(Volume, Ungrouped, Linear(0.001), LEGACY, TextKey::new("unit.ml"), TextKey::new("unit.name.ml"), TextKey::new("unit.plural.ml")),
    unit(Volume, Ungrouped, Linear(0.01), LEGACY, TextKey::new("unit.cl"), TextKey::new("unit.name.cl"), TextKey::new("unit.plural.cl")),
    unit(Volume, Ungrouped, Linear(0.1), LEGACY, TextKey::new("unit.dl"), TextKey::new("unit.name.dl"), TextKey::new("unit.plural.dl")),
    unit(Volume, Ungrouped, Linear(1.0), LEGACY, TextKey::new("unit.l"), TextKey::new("unit.name.l"), TextKey::new("unit.plural.l")),
    unit(Volume, Ungrouped, Linear(0.001), LEGACY, TextKey::new("unit.cm3"), TextKey::new("unit.name.cm3"), TextKey::new("unit.plural.cm3")),
    unit(Volume, Ungrouped, Linear(1000.0), LEGACY, TextKey::new("unit.m3"), TextKey::new("unit.name.m3"), TextKey::new("unit.plural.m3")),
    unit(Volume, Ungrouped, Linear(0.00492892159375), LEGACY, TextKey::new("unit.tsp"), TextKey::new("unit.name.tsp"), TextKey::new("unit.plural.tsp")),
    unit(Volume, Ungrouped, Linear(0.01478676478125), LEGACY, TextKey::new("unit.tbsp"), TextKey::new("unit.name.tbsp"), TextKey::new("unit.plural.tbsp")),
    unit(Volume, Ungrouped, Linear(0.2365882365), LEGACY, TextKey::new("unit.cup"), TextKey::new("unit.name.cup"), TextKey::new("unit.plural.cup")),
    unit(Volume, Ungrouped, Linear(0.0295735295625), LEGACY, TextKey::new("unit.floz_us"), TextKey::new("unit.name.floz_us"), TextKey::new("unit.plural.floz_us")),
    unit(Volume, Ungrouped, Linear(0.0284130625), LEGACY, TextKey::new("unit.floz_uk"), TextKey::new("unit.name.floz_uk"), TextKey::new("unit.plural.floz_uk")),
    unit(Volume, Ungrouped, Linear(0.473176473), LEGACY, TextKey::new("unit.pt_us"), TextKey::new("unit.name.pt_us"), TextKey::new("unit.plural.pt_us")),
    unit(Volume, Ungrouped, Linear(0.56826125), LEGACY, TextKey::new("unit.pt_uk"), TextKey::new("unit.name.pt_uk"), TextKey::new("unit.plural.pt_uk")),
    unit(Volume, Ungrouped, Linear(0.946352946), LEGACY, TextKey::new("unit.qt"), TextKey::new("unit.name.qt"), TextKey::new("unit.plural.qt")),
    unit(Volume, Ungrouped, Linear(3.785411784), LEGACY, TextKey::new("unit.gal_us"), TextKey::new("unit.name.gal_us"), TextKey::new("unit.plural.gal_us")),
    unit(Volume, Ungrouped, Linear(4.54609), LEGACY, TextKey::new("unit.gal_uk"), TextKey::new("unit.name.gal_uk"), TextKey::new("unit.plural.gal_uk")),
    unit(Volume, Si, Linear(1e-6), 0, TextKey::new("unit.ul"), TextKey::new("unit.name.ul"), TextKey::new("unit.plural.ul")),
    noted(Volume, Kitchen, Linear(5e-5), APPROXIMATE | CONVENTION, TextKey::new("unit.drop"), TextKey::new("unit.name.drop"), TextKey::new("unit.plural.drop"), TextKey::new("unit.tip.drop")),
    noted(Volume, Kitchen, Linear(0.25), CONVENTION, TextKey::new("unit.cup_metric"), TextKey::new("unit.name.cup_metric"), TextKey::new("unit.plural.cup_metric"), TextKey::new("unit.tip.cup_metric")),
    unit(Volume, Customary, Linear(0.016387064), 0, TextKey::new("unit.in3"), TextKey::new("unit.name.in3"), TextKey::new("unit.plural.in3")),
    unit(Volume, Customary, Linear(28.316846592), 0, TextKey::new("unit.ft3"), TextKey::new("unit.name.ft3"), TextKey::new("unit.plural.ft3")),
    noted(Volume, Customary, Linear(35.23907016688), HISTORICAL, TextKey::new("unit.bushel"), TextKey::new("unit.name.bushel"), TextKey::new("unit.plural.bushel"), TextKey::new("unit.tip.bushel")),
    noted(Volume, Fun, Linear(158.987294928), CONVENTION, TextKey::new("unit.barrel_oil"), TextKey::new("unit.name.barrel_oil"), TextKey::new("unit.plural.barrel_oil"), TextKey::new("unit.tip.barrel_oil")),
    noted(Volume, Historical, Linear(238.480942392), HISTORICAL | CONVENTION, TextKey::new("unit.hogshead"), TextKey::new("unit.name.hogshead"), TextKey::new("unit.plural.hogshead"), TextKey::new("unit.tip.hogshead")),
    noted(Volume, Historical, Linear(40.91481), HISTORICAL, TextKey::new("unit.firkin"), TextKey::new("unit.name.firkin"), TextKey::new("unit.plural.firkin"), TextKey::new("unit.tip.firkin")),
    noted(Volume, Historical, Linear(3624.556363776), HISTORICAL, TextKey::new("unit.cord"), TextKey::new("unit.name.cord"), TextKey::new("unit.plural.cord"), TextKey::new("unit.tip.cord")),
    noted(Volume, Customary, Linear(1233481.83754752), 0, TextKey::new("unit.acre_foot"), TextKey::new("unit.name.acre_foot"), TextKey::new("unit.plural.acre_foot"), TextKey::new("unit.tip.acre_foot")),
    noted(Volume, Fun, Linear(2_500_000.0), CONVENTION, TextKey::new("unit.olympic_pool"), TextKey::new("unit.name.olympic_pool"), TextKey::new("unit.plural.olympic_pool"), TextKey::new("unit.tip.olympic_pool")),
];
