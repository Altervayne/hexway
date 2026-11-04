//! The electric charge and radiation units: each one's kind, group, size in the kind's base unit and flags, with the
//! catalog keys of its line, its name and its tooltip.

// -- Crate Imports --
use crate::locale::TextKey;

// -- Local Imports --
use super::{noted, unit, APPROXIMATE, CONVENTION, HISTORICAL, Unit};
use super::kinds::Category::{AbsorbedDose, Activity, Charge, DoseEquivalent, Exposure};
use super::kinds::Conv::{Linear};
use super::kinds::Group::{Atomic, Battery, Fun, Historical, Legacy, Planck, Si};

/// The electric charge units.
pub(super) const CHARGE: &[Unit] = &[
    unit(Charge, Si, Linear(1.0), 0, TextKey::new("unit.c_charge"), TextKey::new("unit.name.c_charge"), TextKey::new("unit.plural.c_charge")),
    unit(Charge, Si, Linear(1e-3), 0, TextKey::new("unit.mc"), TextKey::new("unit.name.mc"), TextKey::new("unit.plural.mc")),
    unit(Charge, Si, Linear(1e-6), 0, TextKey::new("unit.uc"), TextKey::new("unit.name.uc"), TextKey::new("unit.plural.uc")),
    noted(Charge, Battery, Linear(3600.0), 0, TextKey::new("unit.ah"), TextKey::new("unit.name.ah"), TextKey::new("unit.plural.ah"), TextKey::new("unit.tip.ah")),
    noted(Charge, Battery, Linear(3.6), 0, TextKey::new("unit.mah"), TextKey::new("unit.name.mah"), TextKey::new("unit.plural.mah"), TextKey::new("unit.tip.mah")),
    noted(Charge, Atomic, Linear(1.602176634e-19), 0, TextKey::new("unit.e_charge"), TextKey::new("unit.name.e_charge"), TextKey::new("unit.plural.e_charge"), TextKey::new("unit.tip.e_charge")),
    noted(Charge, Atomic, Linear(96485.33212331), 0, TextKey::new("unit.faraday"), TextKey::new("unit.name.faraday"), TextKey::new("unit.plural.faraday"), TextKey::new("unit.tip.faraday")),
    noted(Charge, Historical, Linear(1.0 / 2_997_924_580.0), HISTORICAL, TextKey::new("unit.franklin"), TextKey::new("unit.name.franklin"), TextKey::new("unit.plural.franklin"), TextKey::new("unit.tip.franklin")),
    noted(Charge, Planck, Linear(1.875546e-18), APPROXIMATE, TextKey::new("unit.planck_charge"), TextKey::new("unit.name.planck_charge"), TextKey::new("unit.plural.planck_charge"), TextKey::new("unit.tip.planck_charge")),
];

/// The dose equivalent (sv) units.
pub(super) const DOSE_EQUIVALENT: &[Unit] = &[
    unit(DoseEquivalent, Si, Linear(1.0), 0, TextKey::new("unit.sv"), TextKey::new("unit.name.sv"), TextKey::new("unit.plural.sv")),
    unit(DoseEquivalent, Si, Linear(1e-3), 0, TextKey::new("unit.msv"), TextKey::new("unit.name.msv"), TextKey::new("unit.plural.msv")),
    unit(DoseEquivalent, Si, Linear(1e-6), 0, TextKey::new("unit.usv"), TextKey::new("unit.name.usv"), TextKey::new("unit.plural.usv")),
    noted(DoseEquivalent, Legacy, Linear(0.01), HISTORICAL, TextKey::new("unit.rem"), TextKey::new("unit.name.rem"), TextKey::new("unit.plural.rem"), TextKey::new("unit.tip.rem")),
    noted(DoseEquivalent, Legacy, Linear(1e-5), HISTORICAL, TextKey::new("unit.mrem"), TextKey::new("unit.name.mrem"), TextKey::new("unit.plural.mrem"), TextKey::new("unit.tip.mrem")),
    noted(DoseEquivalent, Fun, Linear(1e-7), APPROXIMATE | CONVENTION, TextKey::new("unit.banana"), TextKey::new("unit.name.banana"), TextKey::new("unit.plural.banana"), TextKey::new("unit.tip.banana")),
];

/// The absorbed dose (gy) units.
pub(super) const ABSORBED_DOSE: &[Unit] = &[
    unit(AbsorbedDose, Si, Linear(1.0), 0, TextKey::new("unit.gy"), TextKey::new("unit.name.gy"), TextKey::new("unit.plural.gy")),
    unit(AbsorbedDose, Si, Linear(1e-3), 0, TextKey::new("unit.mgy"), TextKey::new("unit.name.mgy"), TextKey::new("unit.plural.mgy")),
    unit(AbsorbedDose, Si, Linear(1e-6), 0, TextKey::new("unit.ugy"), TextKey::new("unit.name.ugy"), TextKey::new("unit.plural.ugy")),
    noted(AbsorbedDose, Legacy, Linear(0.01), HISTORICAL, TextKey::new("unit.rad_dose"), TextKey::new("unit.name.rad_dose"), TextKey::new("unit.plural.rad_dose"), TextKey::new("unit.tip.rad_dose")),
];

/// The activity (bq) units.
pub(super) const ACTIVITY: &[Unit] = &[
    unit(Activity, Si, Linear(1.0), 0, TextKey::new("unit.bq"), TextKey::new("unit.name.bq"), TextKey::new("unit.plural.bq")),
    unit(Activity, Si, Linear(1e3), 0, TextKey::new("unit.kbq"), TextKey::new("unit.name.kbq"), TextKey::new("unit.plural.kbq")),
    unit(Activity, Si, Linear(1e6), 0, TextKey::new("unit.mbq"), TextKey::new("unit.name.mbq"), TextKey::new("unit.plural.mbq")),
    unit(Activity, Si, Linear(1e9), 0, TextKey::new("unit.gbq"), TextKey::new("unit.name.gbq"), TextKey::new("unit.plural.gbq")),
    noted(Activity, Legacy, Linear(3.7e10), HISTORICAL, TextKey::new("unit.ci"), TextKey::new("unit.name.ci"), TextKey::new("unit.plural.ci"), TextKey::new("unit.tip.ci")),
    noted(Activity, Legacy, Linear(3.7e7), HISTORICAL, TextKey::new("unit.mci"), TextKey::new("unit.name.mci"), TextKey::new("unit.plural.mci"), TextKey::new("unit.tip.mci")),
    noted(Activity, Legacy, Linear(3.7e4), HISTORICAL, TextKey::new("unit.uci"), TextKey::new("unit.name.uci"), TextKey::new("unit.plural.uci"), TextKey::new("unit.tip.uci")),
    noted(Activity, Legacy, Linear(1e6), HISTORICAL, TextKey::new("unit.rutherford"), TextKey::new("unit.name.rutherford"), TextKey::new("unit.plural.rutherford"), TextKey::new("unit.tip.rutherford")),
    noted(Activity, Fun, Linear(1.0 / 60.0), CONVENTION, TextKey::new("unit.dpm"), TextKey::new("unit.name.dpm"), TextKey::new("unit.plural.dpm"), TextKey::new("unit.tip.dpm")),
];

/// The exposure (r) units.
pub(super) const EXPOSURE: &[Unit] = &[
    unit(Exposure, Si, Linear(1.0), 0, TextKey::new("unit.ckg"), TextKey::new("unit.name.ckg"), TextKey::new("unit.plural.ckg")),
    noted(Exposure, Legacy, Linear(2.58e-4), HISTORICAL, TextKey::new("unit.roentgen"), TextKey::new("unit.name.roentgen"), TextKey::new("unit.plural.roentgen"), TextKey::new("unit.tip.roentgen")),
    noted(Exposure, Legacy, Linear(2.58e-7), HISTORICAL, TextKey::new("unit.mroentgen"), TextKey::new("unit.name.mroentgen"), TextKey::new("unit.plural.mroentgen"), TextKey::new("unit.tip.mroentgen")),
    noted(Exposure, Legacy, Linear(2.58e-10), HISTORICAL, TextKey::new("unit.uroentgen"), TextKey::new("unit.name.uroentgen"), TextKey::new("unit.plural.uroentgen"), TextKey::new("unit.tip.uroentgen")),
];
