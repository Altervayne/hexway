//! The length units: each one's kind, group, size in the kind's base unit and flags, with the
//! catalog keys of its line, its name and its tooltip.

// -- Crate Imports --
use crate::locale::TextKey;

// -- Local Imports --
use super::{noted, unit, APPROXIMATE, CONVENTION, HISTORICAL, LEGACY, Unit};
use super::kinds::Category::{Length};
use super::kinds::Conv::{Linear, PerDpi};
use super::kinds::Group::{Astronomy, Fun, Historical, Planck, Si, Small, Typography, Ungrouped};

/// The length units.
pub(super) const LENGTH: &[Unit] = &[
    unit(Length, Ungrouped, Linear(0.001), LEGACY, TextKey::new("unit.mm"), TextKey::new("unit.name.mm"), TextKey::new("unit.plural.mm")),
    unit(Length, Ungrouped, Linear(0.01), LEGACY, TextKey::new("unit.cm"), TextKey::new("unit.name.cm"), TextKey::new("unit.plural.cm")),
    unit(Length, Ungrouped, Linear(1.0), LEGACY, TextKey::new("unit.m"), TextKey::new("unit.name.m"), TextKey::new("unit.plural.m")),
    unit(Length, Ungrouped, Linear(1000.0), LEGACY, TextKey::new("unit.km"), TextKey::new("unit.name.km"), TextKey::new("unit.plural.km")),
    unit(Length, Ungrouped, Linear(0.0254), LEGACY, TextKey::new("unit.in"), TextKey::new("unit.name.in"), TextKey::new("unit.plural.in")),
    unit(Length, Ungrouped, Linear(0.3048), LEGACY, TextKey::new("unit.ft"), TextKey::new("unit.name.ft"), TextKey::new("unit.plural.ft")),
    unit(Length, Ungrouped, Linear(0.9144), LEGACY, TextKey::new("unit.yd"), TextKey::new("unit.name.yd"), TextKey::new("unit.plural.yd")),
    unit(Length, Ungrouped, Linear(1609.344), LEGACY, TextKey::new("unit.mi"), TextKey::new("unit.name.mi"), TextKey::new("unit.plural.mi")),
    unit(Length, Ungrouped, Linear(1852.0), LEGACY, TextKey::new("unit.nmi"), TextKey::new("unit.name.nmi"), TextKey::new("unit.plural.nmi")),
    unit(Length, Si, Linear(1e-9), 0, TextKey::new("unit.nm"), TextKey::new("unit.name.nm"), TextKey::new("unit.plural.nm")),
    unit(Length, Si, Linear(1e-6), 0, TextKey::new("unit.um"), TextKey::new("unit.name.um"), TextKey::new("unit.plural.um")),
    unit(Length, Si, Linear(1e-12), 0, TextKey::new("unit.pm"), TextKey::new("unit.name.pm"), TextKey::new("unit.plural.pm")),
    noted(Length, Small, Linear(1e-10), 0, TextKey::new("unit.angstrom"), TextKey::new("unit.name.angstrom"), TextKey::new("unit.plural.angstrom"), TextKey::new("unit.tip.angstrom")),
    noted(Length, Small, Linear(1e-15), HISTORICAL, TextKey::new("unit.fermi"), TextKey::new("unit.name.fermi"), TextKey::new("unit.plural.fermi"), TextKey::new("unit.tip.fermi")),
    noted(Length, Planck, Linear(1.616255e-35), APPROXIMATE, TextKey::new("unit.planck_length"), TextKey::new("unit.name.planck_length"), TextKey::new("unit.plural.planck_length"), TextKey::new("unit.tip.planck_length")),
    noted(Length, Historical, Linear(2.54e-5), 0, TextKey::new("unit.thou"), TextKey::new("unit.name.thou"), TextKey::new("unit.plural.thou"), TextKey::new("unit.tip.thou")),
    noted(Length, Historical, Linear(0.1016), HISTORICAL, TextKey::new("unit.hand"), TextKey::new("unit.name.hand"), TextKey::new("unit.plural.hand"), TextKey::new("unit.tip.hand")),
    noted(Length, Historical, Linear(0.4572), HISTORICAL | CONVENTION, TextKey::new("unit.cubit"), TextKey::new("unit.name.cubit"), TextKey::new("unit.plural.cubit"), TextKey::new("unit.tip.cubit")),
    noted(Length, Historical, Linear(1.8288), HISTORICAL, TextKey::new("unit.fathom"), TextKey::new("unit.name.fathom"), TextKey::new("unit.plural.fathom"), TextKey::new("unit.tip.fathom")),
    noted(Length, Historical, Linear(5.0292), HISTORICAL, TextKey::new("unit.rod"), TextKey::new("unit.name.rod"), TextKey::new("unit.plural.rod"), TextKey::new("unit.tip.rod")),
    noted(Length, Historical, Linear(20.1168), HISTORICAL, TextKey::new("unit.chain"), TextKey::new("unit.name.chain"), TextKey::new("unit.plural.chain"), TextKey::new("unit.tip.chain")),
    noted(Length, Historical, Linear(201.168), HISTORICAL, TextKey::new("unit.furlong"), TextKey::new("unit.name.furlong"), TextKey::new("unit.plural.furlong"), TextKey::new("unit.tip.furlong")),
    noted(Length, Historical, Linear(4828.032), HISTORICAL, TextKey::new("unit.league"), TextKey::new("unit.name.league"), TextKey::new("unit.plural.league"), TextKey::new("unit.tip.league")),
    noted(Length, Fun, Linear(1.7018), CONVENTION, TextKey::new("unit.smoot"), TextKey::new("unit.name.smoot"), TextKey::new("unit.plural.smoot"), TextKey::new("unit.tip.smoot")),
    noted(Length, Fun, Linear(91.44), CONVENTION, TextKey::new("unit.fb_field_us"), TextKey::new("unit.name.fb_field_us"), TextKey::new("unit.plural.fb_field_us"), TextKey::new("unit.tip.fb_field_us")),
    noted(Length, Fun, Linear(109.728), CONVENTION, TextKey::new("unit.fb_field_us_ez"), TextKey::new("unit.name.fb_field_us_ez"), TextKey::new("unit.plural.fb_field_us_ez"), TextKey::new("unit.tip.fb_field_us_ez")),
    noted(Length, Fun, Linear(105.0), CONVENTION, TextKey::new("unit.fb_pitch_fifa"), TextKey::new("unit.name.fb_pitch_fifa"), TextKey::new("unit.plural.fb_pitch_fifa"), TextKey::new("unit.tip.fb_pitch_fifa")),
    noted(Length, Astronomy, Linear(149_597_870_700.0), 0, TextKey::new("unit.au"), TextKey::new("unit.name.au"), TextKey::new("unit.plural.au"), TextKey::new("unit.tip.au")),
    noted(Length, Astronomy, Linear(299_792_458.0), 0, TextKey::new("unit.ls"), TextKey::new("unit.name.ls"), TextKey::new("unit.plural.ls"), TextKey::new("unit.tip.ls")),
    noted(Length, Astronomy, Linear(17_987_547_480.0), 0, TextKey::new("unit.lmin"), TextKey::new("unit.name.lmin"), TextKey::new("unit.plural.lmin"), TextKey::new("unit.tip.lmin")),
    noted(Length, Astronomy, Linear(1_079_252_848_800.0), 0, TextKey::new("unit.lh"), TextKey::new("unit.name.lh"), TextKey::new("unit.plural.lh"), TextKey::new("unit.tip.lh")),
    noted(Length, Astronomy, Linear(25_902_068_371_200.0), 0, TextKey::new("unit.ld"), TextKey::new("unit.name.ld"), TextKey::new("unit.plural.ld"), TextKey::new("unit.tip.ld")),
    noted(Length, Astronomy, Linear(9_460_730_472_580_800.0), 0, TextKey::new("unit.ly"), TextKey::new("unit.name.ly"), TextKey::new("unit.plural.ly"), TextKey::new("unit.tip.ly")),
    noted(Length, Astronomy, Linear(3.085677581491367e16), 0, TextKey::new("unit.pc"), TextKey::new("unit.name.pc"), TextKey::new("unit.plural.pc"), TextKey::new("unit.tip.pc")),
    noted(Length, Astronomy, Linear(3.085677581491367e19), 0, TextKey::new("unit.kpc"), TextKey::new("unit.name.kpc"), TextKey::new("unit.plural.kpc"), TextKey::new("unit.tip.kpc")),
    noted(Length, Astronomy, Linear(3.085677581491367e22), 0, TextKey::new("unit.mpc"), TextKey::new("unit.name.mpc"), TextKey::new("unit.plural.mpc"), TextKey::new("unit.tip.mpc")),
    noted(Length, Astronomy, Linear(3.085677581491367e25), 0, TextKey::new("unit.gpc"), TextKey::new("unit.name.gpc"), TextKey::new("unit.plural.gpc"), TextKey::new("unit.tip.gpc")),
    noted(Length, Astronomy, Linear(384_399_000.0), APPROXIMATE | CONVENTION, TextKey::new("unit.lunar_distance"), TextKey::new("unit.name.lunar_distance"), TextKey::new("unit.plural.lunar_distance"), TextKey::new("unit.tip.lunar_distance")),
    noted(Length, Astronomy, Linear(6_378_100.0), CONVENTION, TextKey::new("unit.earth_radius"), TextKey::new("unit.name.earth_radius"), TextKey::new("unit.plural.earth_radius"), TextKey::new("unit.tip.earth_radius")),
    noted(Length, Astronomy, Linear(695_700_000.0), CONVENTION, TextKey::new("unit.sun_radius"), TextKey::new("unit.name.sun_radius"), TextKey::new("unit.plural.sun_radius"), TextKey::new("unit.tip.sun_radius")),
    noted(Length, Astronomy, Linear(71_492_000.0), CONVENTION, TextKey::new("unit.jupiter_radius"), TextKey::new("unit.name.jupiter_radius"), TextKey::new("unit.plural.jupiter_radius"), TextKey::new("unit.tip.jupiter_radius")),
    noted(Length, Typography, Linear(0.0254 / 72.0), 0, TextKey::new("unit.pt"), TextKey::new("unit.name.pt"), TextKey::new("unit.plural.pt"), TextKey::new("unit.tip.pt")),
    noted(Length, Typography, Linear(0.0254 / 6.0), 0, TextKey::new("unit.pica"), TextKey::new("unit.name.pica"), TextKey::new("unit.plural.pica"), TextKey::new("unit.tip.pica")),
    noted(Length, Typography, PerDpi { inch_metres: 0.0254 }, CONVENTION, TextKey::new("unit.px"), TextKey::new("unit.name.px"), TextKey::new("unit.plural.px"), TextKey::new("unit.tip.px")),
    noted(Length, Typography, Linear(0.0254 / 1440.0), HISTORICAL, TextKey::new("unit.twip"), TextKey::new("unit.name.twip"), TextKey::new("unit.plural.twip"), TextKey::new("unit.tip.twip")),
    noted(Length, Typography, Linear(0.0254 / 72.27), CONVENTION, TextKey::new("unit.pt_tex"), TextKey::new("unit.name.pt_tex"), TextKey::new("unit.plural.pt_tex"), TextKey::new("unit.tip.pt_tex")),
];
