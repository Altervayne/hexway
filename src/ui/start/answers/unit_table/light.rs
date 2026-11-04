//! The light units: each one's kind, group, size in the kind's base unit and flags, with the
//! catalog keys of its line, its name and its tooltip.

// -- Crate Imports --
use crate::locale::TextKey;

// -- Local Imports --
use super::{noted, unit, APPROXIMATE, HISTORICAL, Unit};
use super::kinds::Category::{Illuminance, Luminance, LuminousFlux, LuminousIntensity};
use super::kinds::Conv::{Linear};
use super::kinds::Group::{Cgs, Customary, Historical, Si};

/// The luminous intensity units.
pub(super) const LUMINOUS_INTENSITY: &[Unit] = &[
    unit(LuminousIntensity, Si, Linear(1.0), 0, TextKey::new("unit.cd"), TextKey::new("unit.name.cd"), TextKey::new("unit.plural.cd")),
    unit(LuminousIntensity, Si, Linear(1e-3), 0, TextKey::new("unit.mcd"), TextKey::new("unit.name.mcd"), TextKey::new("unit.plural.mcd")),
    noted(LuminousIntensity, Historical, Linear(0.981), HISTORICAL | APPROXIMATE, TextKey::new("unit.candlepower"), TextKey::new("unit.name.candlepower"), TextKey::new("unit.plural.candlepower"), TextKey::new("unit.tip.candlepower")),
    noted(LuminousIntensity, Historical, Linear(0.903), HISTORICAL | APPROXIMATE, TextKey::new("unit.hefner"), TextKey::new("unit.name.hefner"), TextKey::new("unit.plural.hefner"), TextKey::new("unit.tip.hefner")),
];

/// The luminance units.
pub(super) const LUMINANCE: &[Unit] = &[
    noted(Luminance, Si, Linear(1.0), 0, TextKey::new("unit.nit"), TextKey::new("unit.name.nit"), TextKey::new("unit.plural.nit"), TextKey::new("unit.tip.nit")),
    noted(Luminance, Cgs, Linear(1e4), HISTORICAL, TextKey::new("unit.stilb"), TextKey::new("unit.name.stilb"), TextKey::new("unit.plural.stilb"), TextKey::new("unit.tip.stilb")),
    noted(Luminance, Cgs, Linear(1.0 / std::f64::consts::PI), HISTORICAL, TextKey::new("unit.apostilb"), TextKey::new("unit.name.apostilb"), TextKey::new("unit.plural.apostilb"), TextKey::new("unit.tip.apostilb")),
    noted(Luminance, Cgs, Linear(1e4 / std::f64::consts::PI), HISTORICAL, TextKey::new("unit.lambert"), TextKey::new("unit.name.lambert"), TextKey::new("unit.plural.lambert"), TextKey::new("unit.tip.lambert")),
    noted(Luminance, Customary, Linear(1.0 / (std::f64::consts::PI * 0.09290304)), 0, TextKey::new("unit.foot_lambert"), TextKey::new("unit.name.foot_lambert"), TextKey::new("unit.plural.foot_lambert"), TextKey::new("unit.tip.foot_lambert")),
];

/// The illuminance units.
pub(super) const ILLUMINANCE: &[Unit] = &[
    unit(Illuminance, Si, Linear(1.0), 0, TextKey::new("unit.lux"), TextKey::new("unit.name.lux"), TextKey::new("unit.plural.lux")),
    noted(Illuminance, Customary, Linear(1.0 / 0.09290304), 0, TextKey::new("unit.foot_candle"), TextKey::new("unit.name.foot_candle"), TextKey::new("unit.plural.foot_candle"), TextKey::new("unit.tip.foot_candle")),
    noted(Illuminance, Cgs, Linear(1e4), HISTORICAL, TextKey::new("unit.phot"), TextKey::new("unit.name.phot"), TextKey::new("unit.plural.phot"), TextKey::new("unit.tip.phot")),
    noted(Illuminance, Cgs, Linear(1e-3), HISTORICAL, TextKey::new("unit.nox"), TextKey::new("unit.name.nox"), TextKey::new("unit.plural.nox"), TextKey::new("unit.tip.nox")),
];

/// The luminous flux units.
pub(super) const LUMINOUS_FLUX: &[Unit] = &[
    unit(LuminousFlux, Si, Linear(1.0), 0, TextKey::new("unit.lm"), TextKey::new("unit.name.lm"), TextKey::new("unit.plural.lm")),
    unit(LuminousFlux, Si, Linear(1e3), 0, TextKey::new("unit.klm"), TextKey::new("unit.name.klm"), TextKey::new("unit.plural.klm")),
    noted(LuminousFlux, Si, Linear(1.0), 0, TextKey::new("unit.cdsr"), TextKey::new("unit.name.cdsr"), TextKey::new("unit.plural.cdsr"), TextKey::new("unit.tip.cdsr")),
];
