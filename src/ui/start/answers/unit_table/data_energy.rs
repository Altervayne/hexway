//! The data and energy units: each one's kind, group, size in the kind's base unit and flags, with the
//! catalog keys of its line, its name and its tooltip.

// -- Crate Imports --
use crate::locale::TextKey;

// -- Local Imports --
use super::{noted, unit, APPROXIMATE, BRAND, CONVENTION, EXBI, GIBI, HISTORICAL, KIBI, LEGACY, MEBI, PEBI, TEBI, Unit};
use super::kinds::Category::{Data, Energy};
use super::kinds::Conv::{Linear};
use super::kinds::Group::{Atomic, Binary, Bits, Cgs, Decimal, Explosive, Fun, Heat, Mechanical, Planck, Si, Ungrouped};

/// The data units.
pub(super) const DATA: &[Unit] = &[
    unit(Data, Decimal, Linear(1.0), LEGACY, TextKey::new("unit.byte"), TextKey::new("unit.name.byte"), TextKey::new("unit.plural.byte")),
    unit(Data, Decimal, Linear(1e3), LEGACY, TextKey::new("unit.kb"), TextKey::new("unit.name.kb"), TextKey::new("unit.plural.kb")),
    unit(Data, Decimal, Linear(1e6), LEGACY, TextKey::new("unit.mb"), TextKey::new("unit.name.mb"), TextKey::new("unit.plural.mb")),
    unit(Data, Decimal, Linear(1e9), LEGACY, TextKey::new("unit.gb"), TextKey::new("unit.name.gb"), TextKey::new("unit.plural.gb")),
    unit(Data, Decimal, Linear(1e12), LEGACY, TextKey::new("unit.tb"), TextKey::new("unit.name.tb"), TextKey::new("unit.plural.tb")),
    unit(Data, Decimal, Linear(1e15), LEGACY, TextKey::new("unit.pb"), TextKey::new("unit.name.pb"), TextKey::new("unit.plural.pb")),
    unit(Data, Binary, Linear(KIBI), LEGACY, TextKey::new("unit.kib"), TextKey::new("unit.name.kib"), TextKey::new("unit.plural.kib")),
    unit(Data, Binary, Linear(MEBI), LEGACY, TextKey::new("unit.mib"), TextKey::new("unit.name.mib"), TextKey::new("unit.plural.mib")),
    unit(Data, Binary, Linear(GIBI), LEGACY, TextKey::new("unit.gib"), TextKey::new("unit.name.gib"), TextKey::new("unit.plural.gib")),
    unit(Data, Binary, Linear(TEBI), LEGACY, TextKey::new("unit.tib"), TextKey::new("unit.name.tib"), TextKey::new("unit.plural.tib")),
    unit(Data, Binary, Linear(PEBI), LEGACY, TextKey::new("unit.pib"), TextKey::new("unit.name.pib"), TextKey::new("unit.plural.pib")),
    unit(Data, Bits, Linear(0.125), LEGACY, TextKey::new("unit.bit"), TextKey::new("unit.name.bit"), TextKey::new("unit.plural.bit")),
    unit(Data, Bits, Linear(125.0), LEGACY, TextKey::new("unit.kbit"), TextKey::new("unit.name.kbit"), TextKey::new("unit.plural.kbit")),
    unit(Data, Bits, Linear(125_000.0), LEGACY, TextKey::new("unit.mbit"), TextKey::new("unit.name.mbit"), TextKey::new("unit.plural.mbit")),
    unit(Data, Bits, Linear(1.25e8), LEGACY, TextKey::new("unit.gbit"), TextKey::new("unit.name.gbit"), TextKey::new("unit.plural.gbit")),
    noted(Data, Bits, Linear(0.5), 0, TextKey::new("unit.nibble"), TextKey::new("unit.name.nibble"), TextKey::new("unit.plural.nibble"), TextKey::new("unit.tip.nibble")),
    unit(Data, Decimal, Linear(1e18), 0, TextKey::new("unit.eb"), TextKey::new("unit.name.eb"), TextKey::new("unit.plural.eb")),
    unit(Data, Binary, Linear(EXBI), 0, TextKey::new("unit.eib"), TextKey::new("unit.name.eib"), TextKey::new("unit.plural.eib")),
    unit(Data, Bits, Linear(1.25e11), 0, TextKey::new("unit.tbit"), TextKey::new("unit.name.tbit"), TextKey::new("unit.plural.tbit")),
];

/// The energy units.
pub(super) const ENERGY: &[Unit] = &[
    unit(Energy, Ungrouped, Linear(1.0), LEGACY, TextKey::new("unit.j"), TextKey::new("unit.name.j"), TextKey::new("unit.plural.j")),
    unit(Energy, Ungrouped, Linear(1000.0), LEGACY, TextKey::new("unit.kj"), TextKey::new("unit.name.kj"), TextKey::new("unit.plural.kj")),
    unit(Energy, Ungrouped, Linear(4.184), LEGACY, TextKey::new("unit.cal"), TextKey::new("unit.name.cal"), TextKey::new("unit.plural.cal")),
    unit(Energy, Ungrouped, Linear(4184.0), LEGACY, TextKey::new("unit.kcal"), TextKey::new("unit.name.kcal"), TextKey::new("unit.plural.kcal")),
    unit(Energy, Ungrouped, Linear(3600.0), LEGACY, TextKey::new("unit.wh"), TextKey::new("unit.name.wh"), TextKey::new("unit.plural.wh")),
    unit(Energy, Ungrouped, Linear(3.6e6), LEGACY, TextKey::new("unit.kwh"), TextKey::new("unit.name.kwh"), TextKey::new("unit.plural.kwh")),
    unit(Energy, Ungrouped, Linear(1055.05585262), LEGACY, TextKey::new("unit.btu"), TextKey::new("unit.name.btu"), TextKey::new("unit.plural.btu")),
    unit(Energy, Si, Linear(1e6), 0, TextKey::new("unit.mj"), TextKey::new("unit.name.mj"), TextKey::new("unit.plural.mj")),
    unit(Energy, Si, Linear(1e9), 0, TextKey::new("unit.gj"), TextKey::new("unit.name.gj"), TextKey::new("unit.plural.gj")),
    noted(Energy, Heat, Linear(4.1868), 0, TextKey::new("unit.cal_it"), TextKey::new("unit.name.cal_it"), TextKey::new("unit.plural.cal_it"), TextKey::new("unit.tip.cal_it")),
    noted(Energy, Heat, Linear(105_480_400.0), CONVENTION, TextKey::new("unit.therm"), TextKey::new("unit.name.therm"), TextKey::new("unit.plural.therm"), TextKey::new("unit.tip.therm")),
    unit(Energy, Mechanical, Linear(1.3558179483314003), 0, TextKey::new("unit.ftlbf"), TextKey::new("unit.name.ftlbf"), TextKey::new("unit.plural.ftlbf")),
    noted(Energy, Cgs, Linear(1e-7), HISTORICAL, TextKey::new("unit.erg"), TextKey::new("unit.name.erg"), TextKey::new("unit.plural.erg"), TextKey::new("unit.tip.erg")),
    noted(Energy, Atomic, Linear(1.602176634e-19), 0, TextKey::new("unit.ev"), TextKey::new("unit.name.ev"), TextKey::new("unit.plural.ev"), TextKey::new("unit.tip.ev")),
    unit(Energy, Atomic, Linear(1.602176634e-16), 0, TextKey::new("unit.kev"), TextKey::new("unit.name.kev"), TextKey::new("unit.plural.kev")),
    unit(Energy, Atomic, Linear(1.602176634e-13), 0, TextKey::new("unit.mev"), TextKey::new("unit.name.mev"), TextKey::new("unit.plural.mev")),
    unit(Energy, Atomic, Linear(1.602176634e-10), 0, TextKey::new("unit.gev"), TextKey::new("unit.name.gev"), TextKey::new("unit.plural.gev")),
    noted(Energy, Explosive, Linear(4.184e9), CONVENTION, TextKey::new("unit.tnt"), TextKey::new("unit.name.tnt"), TextKey::new("unit.plural.tnt"), TextKey::new("unit.tip.tnt")),
    noted(Energy, Explosive, Linear(4.184e12), CONVENTION, TextKey::new("unit.ktnt"), TextKey::new("unit.name.ktnt"), TextKey::new("unit.plural.ktnt"), TextKey::new("unit.tip.ktnt")),
    noted(Energy, Explosive, Linear(4.184e15), CONVENTION, TextKey::new("unit.mtnt"), TextKey::new("unit.name.mtnt"), TextKey::new("unit.plural.mtnt"), TextKey::new("unit.tip.mtnt")),
    noted(Energy, Fun, Linear(1e44), CONVENTION, TextKey::new("unit.foe"), TextKey::new("unit.name.foe"), TextKey::new("unit.plural.foe"), TextKey::new("unit.tip.foe")),
    noted(Energy, Planck, Linear(1.956082e9), APPROXIMATE, TextKey::new("unit.planck_energy"), TextKey::new("unit.name.planck_energy"), TextKey::new("unit.plural.planck_energy"), TextKey::new("unit.tip.planck_energy")),
    noted(Energy, Fun, Linear(2_259_360.0), APPROXIMATE | CONVENTION | BRAND, TextKey::new("unit.bigmac_2010"), TextKey::new("unit.name.bigmac_2010"), TextKey::new("unit.plural.bigmac_2010"), TextKey::new("unit.tip.bigmac_2010")),
    noted(Energy, Fun, Linear(2_803_280.0), APPROXIMATE | CONVENTION | BRAND, TextKey::new("unit.whopper_2010"), TextKey::new("unit.name.whopper_2010"), TextKey::new("unit.plural.whopper_2010"), TextKey::new("unit.tip.whopper_2010")),
];
