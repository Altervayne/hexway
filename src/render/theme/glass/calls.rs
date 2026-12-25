//! What a call lays under a button's text over glass. On frosted and smoked
//! glass it is the call's glow, held to the share that leaves the text
//! readable. On the lens, whose own colour would swallow a glow, it is a plate
//! of the call's hue, as deep or as pale as it has to be to stand out there.

// -- Crate Imports --
use super::super::color_math::Rgb8;
use super::bar::CallShares;
use super::colour::{BLACK, Levels, WHITE, apart, from_lch, levels, nudged, over, rounded, to_lch};
use super::palettes::runs_dark;
use super::solver::{GlassSurface, MARK, ON_PLATE, kept, worst, worst_kept};
use crate::render::color::Color;

// ########################
// # On frosted and smoke #
// ########################

/// How much of `colour` a call's plate and its breath carry, at most
/// `wanted`, the main ink still reading on both together over a plate at rest.
fn held_shares(colour: Color, surface: &GlassSurface, (plate, weak, breath): (f32, f32, f32)) -> CallShares {
    const STEP: f64 = 0.01;
    let (ink, drawn) = (levels(surface.ink), levels(Rgb8::from_color(colour)));
    let (rest, tint) = (f64::from(surface.hovered / 2.0), levels(surface.tint));
    let reads = |share: f64| {
        let measure = |body| kept(ink, over(drawn, share, over(ink, rest, body)));
        worst(measure, tint, f64::from(surface.strength), f64::from(surface.sheen)) >= ON_PLATE
    };
    let together = |plate: f64, breath: f64| 1.0 - (1.0 - plate) * (1.0 - breath);
    let wanted = [plate, breath].map(f64::from);
    // Both give way at one rate, so a call that has to be faint still breathes.
    let fits = (0..=100).rev().map(|step| STEP * f64::from(step)).find(|part| reads(together(wanted[0] * part, wanted[1] * part)));
    let [plate, breath] = wanted.map(|share| (share * fits.unwrap_or(0.0)) as f32);
    CallShares { colour, plate, weak: weak.min(plate), breath_colour: colour, breath }
}

/// The same for a colour that may leave its mark's: a mark moved toward the
/// ink to be seen takes from the text it lies under, so it moves back, away
/// from the ink, until it carries all that is `wanted`.
pub(super) fn call_shares(colour: Color, surface: &GlassSurface, wanted: (f32, f32, f32)) -> CallShares {
    const FINEST: f64 = 0.01;
    const FURTHEST: i32 = 100;
    let away = if runs_dark(surface) { -FINEST } else { FINEST };
    let shade = |step: i32| rounded(nudged(levels(Rgb8::from_color(colour)), away * f64::from(step))).to_color();
    let mut best = held_shares(colour, surface, wanted);
    for step in 1..=FURTHEST {
        if best.plate >= wanted.0 {
            break;
        }
        let shares = held_shares(shade(step), surface, wanted);
        best = if shares.plate > best.plate { shares } else { best };
    }
    best
}

// ###############
// # On the lens #
// ###############

/// How much of its colour a call's plate carries, on the lane's side and
/// across, and how strong the breath over it is.
const PLATE: f64 = 0.92;
const ACROSS: f64 = 0.80;
const BREATH: f32 = 0.14;
/// How far a call looks at least from what it must not be taken for, where
/// its text or mark allows it.
const STANDS_OUT: f64 = 0.10;
/// Shades closer in chroma than this are as colourful as one another, and the
/// one that stands out most is taken.
const AS_COLOURFUL: f64 = 0.02;
/// How far is plain at a glance, and taken before a more colourful shade.
const PLAIN: f64 = 0.15;
/// The lightness a shade may have, in hundredths. A deeper one of a hue is
/// taken for black, which a grey may be.
const DEEPEST: i32 = 28;
const DEEPEST_GREY: i32 = 10;
const PALEST: i32 = 97;
/// The chroma under which a colour is a grey.
const GREY: f64 = 0.04;
/// How much of a hue's own chroma its shades may be down to.
const CHROMAS: [f64; 3] = [1.0, 0.6, 0.3];

/// The most colourful shade of `hue` that `reads` and is `PLAIN` from all
/// it is told from, `distance` being how far that is, or else `STANDS_OUT`; the
/// furthest when none is.
fn standing_out(hue: Color, distance: impl Fn(Levels) -> f64, reads: impl Fn(Levels) -> bool) -> Option<Levels> {
    let [_, chroma, hue] = to_lch(levels(Rgb8::from_color(hue)));
    let shade = |step: i32, part: f64| levels(rounded(from_lch([f64::from(step) / 100.0, chroma * part, hue])));
    let deepest = if chroma < GREY { DEEPEST_GREY } else { DEEPEST };
    let shades = CHROMAS.into_iter().flat_map(|part| (deepest..=PALEST).map(move |step| (step, part)));
    let rank = |shade: Levels| {
        let far = distance(shade);
        let colourful = (to_lch(shade)[1] / AS_COLOURFUL).round();
        // No shade is a hundred steps of colour.
        match far {
            _ if far >= PLAIN => 100.0 + colourful + far,
            _ if far >= STANDS_OUT => 1.0 + colourful + far,
            _ => far,
        }
    };
    let ranked = shades.map(|(step, part)| shade(step, part)).filter(|shade| reads(*shade)).map(|shade| (rank(shade), shade));
    ranked.max_by(|one, other| one.0.total_cmp(&other.0)).map(|(_, shade)| shade)
}

/// The plate of a call of `hue`, whose mark on the bar is `mark`: the most
/// colourful shade of that hue that stands out from the lens and from a plate
/// `open` on it, with the ink and the mark reading on it; the one furthest
/// from both when none does.
pub(super) fn lens_call(hue: Color, mark: Color, open: f32, surface: &GlassSurface) -> CallShares {
    let (ink, mark, tint) = (levels(surface.ink), levels(Rgb8::from_color(mark)), levels(surface.tint));
    let strength = f64::from(surface.strength);
    let reads = |shade: Levels| {
        let on = |what: Levels, share: f64| worst(|body| kept(what, over(shade, share, body)), tint, strength, f64::from(surface.sheen));
        [PLATE, ACROSS].iter().all(|share| on(ink, *share) >= ON_PLATE && on(mark, *share) >= MARK)
    };
    // Seen where it is least itself, across from the lane.
    let away = if runs_dark(surface) { BLACK } else { WHITE };
    let opened = over(away, f64::from(open), tint);
    let distance = |shade: Levels| {
        let across = over(shade, ACROSS, tint);
        apart(across, tint).min(apart(across, opened))
    };
    let shade = standing_out(hue, distance, reads).unwrap_or(away);
    CallShares {
        colour: rounded(shade).to_color(),
        plate: PLATE as f32,
        weak: ACROSS as f32,
        breath_colour: rounded(away).to_color(),
        breath: BREATH,
    }
}

// ###############
// # On the dock #
// ###############

/// The ring behind a dock's icon that calls, for each call. It covers what is
/// behind it, since no text lies on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockRings {
    pub error: Color,
    pub attention: Color,
    pub paused: Color,
}

/// The rings of an error, a call for attention and a pause, whose `hues`
/// these are, on the glass of `surface`: each told from the bare glass, from
/// `plates` on it and from the other rings, over a light, a dark and a grey
/// wallpaper.
pub(super) fn dock_rings([error, attention, paused]: [Color; 3], plates: [Color; 2], surface: &GlassSurface) -> DockRings {
    let (ink, tint) = (levels(surface.ink), levels(surface.tint));
    let mut told: Vec<Levels> = Vec::new();
    for behind in [WHITE, [128.0; 3], BLACK] {
        let bare = over(tint, f64::from(surface.strength), behind);
        told.push(bare);
        told.extend(plates.map(|plate| over(levels(Rgb8::from_color(plate)), f64::from(plate.alpha), bare)));
    }
    let mut ring = |hue: Color| {
        let distance = |shade: Levels| told.iter().map(|other| apart(shade, *other)).fold(f64::MAX, f64::min);
        // The mark in the ink lies partly on the ring. One as strong as the
        // ink will do where no shade leaves the mark to be seen on it.
        let under = standing_out(hue, distance, |shade| kept(ink, shade) >= MARK);
        let shade = under.filter(|shade| distance(*shade) >= STANDS_OUT).unwrap_or_else(|| {
            let marks = |shade: Levels| kept(ink, shade) >= MARK || worst_kept(shade, surface) >= MARK;
            standing_out(hue, distance, marks).unwrap_or(ink)
        });
        told.push(shade);
        rounded(shade).to_color()
    };
    let (error, paused) = (ring(error), ring(paused));
    DockRings { error, attention: ring(attention), paused }
}
