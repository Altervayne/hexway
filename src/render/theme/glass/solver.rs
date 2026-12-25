//! The tint solver: turns a material and a ground into tints and inks, and
//! finds the least tint at which every text and mark keeps its contrast
//! whatever is behind. Pure white and pure black are the two extremes, so a
//! picture between them holds too. A ratio is met with the levels eight-bit
//! blending can lose already taken off it.

// -- Crate Imports --
use super::super::color_math::Rgb8;
use super::super::ground::Ground;
use super::colour::{BLACK, Levels, WHITE, contrast, levels, luminance, nudged, over, rounded};

// ###########
// # Figures #
// ###########

/// The contrasts text and marks keep: main text, second text and both on the
/// lens, a mark, and text on a plate of its own.
pub(super) const TEXT_MAIN: f64 = 5.5;
pub(super) const TEXT_SECOND: f64 = 4.6;
pub(super) const MARK: f64 = 3.1;
pub(super) const ON_PLATE: f64 = 4.5;

/// How much ink a tile's plate carries, and what a hovered and an open plate
/// carry where their text allows it.
pub(super) const TILE: f64 = 0.055;
const PANEL_VEILS: [f64; 2] = [0.08, 0.14];
const BAR_VEILS: [f64; 2] = [0.11, 0.2];
/// The faintest plate that still shows. The bar's tint always leaves room for
/// it: text on the lens has none to spare otherwise.
const FAINTEST_VEIL: f64 = 0.04;

/// What is behind a surface that floats over windows lies between these.
pub(super) const ANYTHING: [Levels; 2] = [WHITE, BLACK];

/// The levels a channel can be off once blended: the tint, its strength, a
/// plate over it and the compositor's own blend each round once.
const ROUNDING: f64 = 2.0;

/// The strongest a tint gets, and how finely it is searched.
const MOST: f64 = 0.94;
const STEP: f64 = 0.01;

/// The white wash at a surface's lit edge, where text stands: on the bar, on
/// the dock at its marks, and on a panel. Dark ink gains from a brighter one.
const BAR_SHEEN: f64 = 0.05;
const LENS_BAR_SHEEN: f64 = 0.14;
const DOCK_SHEEN: f64 = 0.02;
const PANEL_SHEEN: f64 = 0.03;

/// How far the lens's depth is darker than its tint, in lightness, and how
/// much of it lies over the dock's marks.
const DEPTH: f64 = -0.2;
const DEPTH_AT_MARKS: f64 = 0.27;

/// How much of the lens's colour its panels take.
const LENS_IN_PANELS: f64 = 0.06;

const DARK_INK: Rgb8 = Rgb8::new(0x15, 0x12, 0x0E);
const LIGHT_INK: Rgb8 = Rgb8::new(0xFF, 0xFF, 0xFF);

// #############
// # Materials #
// #############

/// What the glass is made of. The lens takes any colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassMaterial {
    Frosted,
    Smoked,
    Lens(Rgb8),
}

/// One kind of surface: its tint and that tint's strength over the blur, the
/// opaque colour that stands in for both, its inks, and how much ink a hovered
/// and an open plate carry on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassSurface {
    pub tint: Rgb8,
    pub strength: f32,
    pub solid: Rgb8,
    pub ink: Rgb8,
    pub second_ink: Rgb8,
    pub hovered: f32,
    pub open: f32,
    /// The white wash at the lit edge.
    pub sheen: f32,
}

/// The tints of a material on one ground, each strength holding over anything.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassTints {
    pub bar: GlassSurface,
    /// The dock wears the bar's tint. It carries marks in the ink and no text,
    /// so its tint may be far clearer.
    pub dock_strength: f32,
    /// Start, menus and panels: a neutral ground under every material.
    pub panel: GlassSurface,
    /// The opaque ground of an open notch.
    pub core: Rgb8,
}

/// The neutral ground of a material, or the smoked bar's own.
struct Neutral {
    tint: Rgb8,
    solid: Rgb8,
    ink: Rgb8,
    second_ink: Rgb8,
}

const fn neutral(tint: [u8; 3], solid: [u8; 3], ink: [u8; 3], second_ink: [u8; 3]) -> Neutral {
    const fn colour([red, green, blue]: [u8; 3]) -> Rgb8 {
        Rgb8::new(red, green, blue)
    }
    Neutral { tint: colour(tint), solid: colour(solid), ink: colour(ink), second_ink: colour(second_ink) }
}

const FROSTED_DARK: Neutral = neutral([0x27, 0x27, 0x2A], [0x23, 0x23, 0x26], [0xF5, 0xF5, 0xF7], [0xCB, 0xCB, 0xD0]);
const FROSTED_LIGHT: Neutral = neutral([0xF6, 0xF6, 0xF8], [0xF6, 0xF6, 0xF8], [0x1D, 0x1D, 0x1F], [0x48, 0x48, 0x4D]);
const SMOKED_DARK: Neutral = neutral([0x15, 0x12, 0x0E], [0x1B, 0x17, 0x12], [0xEF, 0xEB, 0xE4], [0xC3, 0xBC, 0xB1]);
const SMOKED_LIGHT: Neutral = neutral([0xEA, 0xDF, 0xD0], [0xEA, 0xDF, 0xD0], [0x1F, 0x1B, 0x16], [0x43, 0x38, 0x2B]);
/// In light the smoked bar and dock are a deeper haze than its panels.
const SMOKED_LIGHT_BAR: Neutral = neutral([0xCB, 0xA6, 0x84], [0xCD, 0xB4, 0x99], [0x17, 0x12, 0x0C], [0x2B, 0x21, 0x18]);

impl GlassMaterial {
    fn neutral(self, ground: Ground) -> (Neutral, Rgb8) {
        match (self, ground) {
            (GlassMaterial::Frosted, Ground::Dark) => (FROSTED_DARK, Rgb8::new(0x16, 0x16, 0x18)),
            (GlassMaterial::Frosted, Ground::Light) => (FROSTED_LIGHT, Rgb8::new(0xFE, 0xFE, 0xFF)),
            (_, Ground::Dark) => (SMOKED_DARK, Rgb8::new(0x11, 0x0E, 0x0A)),
            (_, Ground::Light) => (SMOKED_LIGHT, Rgb8::new(0xF6, 0xEF, 0xE5)),
        }
    }

    /// The least tint of the bar and of the dock. Light glass over a dark
    /// picture turns to mud before its text fails, so it starts higher.
    fn least(self, ground: Ground) -> (f64, f64) {
        match (self, ground) {
            (GlassMaterial::Frosted, Ground::Dark) => (0.5, 0.36),
            (GlassMaterial::Frosted, Ground::Light) => (0.74, 0.36),
            (GlassMaterial::Smoked, Ground::Dark) => (0.5, 0.42),
            (GlassMaterial::Smoked, Ground::Light) => (0.66, 0.58),
            (GlassMaterial::Lens(_), _) => (0.6, 0.5),
        }
    }
}

// ###########
// # Solving #
// ###########

/// The contrast `ink` surely keeps on `body` once both are eight-bit: `body`
/// taken `ROUNDING` levels toward the ink.
pub(super) fn kept(ink: Levels, body: Levels) -> f64 {
    let toward = if luminance(ink) > luminance(body) { ROUNDING } else { -ROUNDING };
    contrast(ink, body.map(|level| (level + toward).clamp(0.0, 255.0)))
}

/// The lowest `measure` gives on `tint` at `strength` over anything, the sheen
/// counted when it hurts.
pub(super) fn worst(measure: impl Fn(Levels) -> f64, tint: Levels, strength: f64, sheen: f64) -> f64 {
    ANYTHING.iter().fold(f64::MAX, |low, under| {
        let body = over(tint, strength, *under);
        low.min(measure(body)).min(measure(over(WHITE, sheen, body)))
    })
}

/// The least strength from `least` to `most` at which `holds`.
fn solve(least: f64, most: f64, holds: impl Fn(f64) -> bool) -> Option<f64> {
    let steps = ((most - least) / STEP).round() as u32;
    (0..=steps).map(|step| least + STEP * f64::from(step)).find(|strength| holds(*strength))
}

/// The most ink up to `wanted` a plate on `tint` at `strength` carries with
/// text on it still read; none when the bare tint only just holds.
fn plate_ink(wanted: f64, ink: Levels, (tint, strength, sheen): (Levels, f64, f64)) -> f64 {
    let steps = (wanted / STEP).round() as u32;
    let holds = |veil: f64| worst(|body| kept(ink, over(ink, veil, body)), tint, strength, sheen) >= ON_PLATE;
    (0..=steps).rev().map(|step| STEP * f64::from(step)).find(|veil| holds(*veil)).unwrap_or(0.0)
}

/// The lens's tint and ink for a picked colour. Each ink asks how far the
/// colour's lightness must move away from it before text holds over anything;
/// the ink that moves it least wins, and the better contrast on a tie. Most
/// colours never move.
pub(super) fn lens(picked: Rgb8) -> (Rgb8, Rgb8) {
    const HOLDS: f64 = TEXT_SECOND + 0.3;
    let colour = levels(picked);
    let reach = |ink: Rgb8, step: f64| {
        let reads = levels(ink);
        let holds = |tint: Levels| {
            solve(0.5, 0.9, |strength| worst(|body| contrast(reads, body), tint, strength, BAR_SHEEN) >= HOLDS).is_some()
        };
        let (mut tint, mut moved) = (colour, 0);
        while !holds(tint) && moved < 200 {
            moved += 1;
            tint = nudged(colour, step * f64::from(moved));
        }
        (moved, tint, ink)
    };
    let (dark, light) = (reach(DARK_INK, 0.004), reach(LIGHT_INK, -0.004));
    let ratio = |(_, tint, ink): (i32, Levels, Rgb8)| contrast(tint, levels(ink));
    let darker = if dark.0 == light.0 { ratio(dark) >= ratio(light) } else { dark.0 < light.0 };
    let (_, tint, ink) = if darker { dark } else { light };
    (rounded(tint), ink)
}

/// The colour a lens picked as `picked` is drawn in.
pub fn glass_lens(picked: Rgb8) -> Rgb8 {
    lens(picked).0
}

// #########
// # Tints #
// #########

/// The tints and inks of `material` on `ground`.
pub fn glass_tints(material: GlassMaterial, ground: Ground) -> GlassTints {
    let (neutral, core) = material.neutral(ground);
    let (least_bar, least_dock) = material.least(ground);
    let (bar, main, panel_tint) = match material {
        GlassMaterial::Lens(picked) => {
            let (tint, ink) = lens(picked);
            // One ink on the bar: a paler date would cost far more tint.
            let bar = Neutral { tint, solid: tint, ink, second_ink: ink };
            (bar, TEXT_SECOND, rounded(over(levels(tint), LENS_IN_PANELS, levels(neutral.tint))))
        }
        GlassMaterial::Smoked if ground == Ground::Light => (SMOKED_LIGHT_BAR, TEXT_MAIN, neutral.tint),
        _ => (Neutral { ..neutral }, TEXT_MAIN, neutral.tint),
    };
    GlassTints {
        dock_strength: dock_strength(material, &bar, least_dock) as f32,
        bar: bar_surface(material, bar, (main, least_bar)),
        panel: panel_surface(Neutral { tint: panel_tint, ..neutral }, ground),
        core,
    }
}

fn bar_surface(material: GlassMaterial, bar: Neutral, (main, least): (f64, f64)) -> GlassSurface {
    let (tint, ink, second) = (levels(bar.tint), levels(bar.ink), levels(bar.second_ink));
    let strength = solve(least, MOST, |strength| {
        worst(|body| kept(ink, body), tint, strength, BAR_SHEEN) >= main
            && worst(|body| kept(second, body), tint, strength, BAR_SHEEN) >= TEXT_SECOND
            && worst(|body| kept(ink, over(ink, FAINTEST_VEIL, body)), tint, strength, BAR_SHEEN) >= ON_PLATE
    })
    .unwrap_or(MOST);
    let dark_ink = luminance(levels(bar.ink)) < luminance(tint);
    let sheen = if dark_ink && matches!(material, GlassMaterial::Lens(_)) { LENS_BAR_SHEEN } else { BAR_SHEEN };
    surface(bar, strength, BAR_SHEEN, BAR_VEILS, sheen)
}

/// The dock's marks hold on the bare tint and, on the lens, on its depth.
fn dock_strength(material: GlassMaterial, bar: &Neutral, least: f64) -> f64 {
    let (tint, ink) = (levels(bar.tint), levels(bar.ink));
    let deep = nudged(tint, DEPTH);
    let lens = matches!(material, GlassMaterial::Lens(_));
    solve(least, MOST, |strength| {
        worst(|body| kept(ink, body), tint, strength, DOCK_SHEEN) >= MARK
            && (!lens || worst(|body| kept(ink, over(deep, DEPTH_AT_MARKS, body)), tint, strength, 0.0) >= MARK)
    })
    .unwrap_or(MOST)
}

fn panel_surface(panel: Neutral, ground: Ground) -> GlassSurface {
    let least = match ground {
        Ground::Dark => 0.82,
        Ground::Light => 0.88,
    };
    let (tint, ink, second) = (levels(panel.tint), levels(panel.ink), levels(panel.second_ink));
    let strength = solve(least, MOST, |strength| {
        worst(|body| kept(ink, body), tint, strength, PANEL_SHEEN) >= TEXT_MAIN
            && worst(|body| kept(second, body), tint, strength, PANEL_SHEEN) >= TEXT_SECOND
            && worst(|body| kept(second, over(ink, TILE, body)), tint, strength, 0.0) >= ON_PLATE
    })
    .unwrap_or(MOST);
    surface(panel, strength, PANEL_SHEEN, PANEL_VEILS, 0.0)
}

fn surface(colours: Neutral, strength: f64, counted: f64, veils: [f64; 2], sheen: f64) -> GlassSurface {
    let Neutral { tint, solid, ink, second_ink } = colours;
    let [hovered, open] = veils.map(|veil| plate_ink(veil, levels(ink), (levels(tint), strength, counted)) as f32);
    GlassSurface { tint, strength: strength as f32, solid, ink, second_ink, hovered, open, sheen: sheen as f32 }
}

/// The lowest contrast `ink` keeps on the tint of `surface` over anything.
pub(super) fn worst_kept(ink: Levels, surface: &GlassSurface) -> f64 {
    let strength = f64::from(surface.strength);
    worst(|body| kept(ink, body), levels(surface.tint), strength, PANEL_SHEEN.max(f64::from(surface.sheen)))
}
