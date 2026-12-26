//! What a bar and a dock draw with over glass. Their palettes are the
//! material's opaque ones with every line, track and mark turned to ink over
//! whatever shows through, and every colour that marks something moved until
//! it reads there. Text on a plate takes the main ink.

// -- Crate Imports --
use super::super::color_math::Rgb8;
use super::super::derive::AccentChoice;
use super::super::ground::Ground;
use super::super::logo_inks::LogoInks;
use super::super::palette::Palette;
use super::calls::{DockRings, call_shares, dock_rings, lens_call};
use super::colour::{BLACK, WHITE, contrast, levels, rounded};
use super::finish::{GlassFinish, glass_finish, lens_core, thin_lens};
use super::palettes::{glass_palettes, runs_dark, shades};
use super::solved::{Last, glass_tints, place};
use super::solver::{GlassMaterial, GlassSurface, MARK, ON_PLATE, worst_kept};
use crate::render::color::Color;

/// How much ink lines, tracks and what is off carry over glass.
pub(super) const HAIRLINE: f32 = 0.14;
pub(super) const STRONG_LINE: f32 = 0.45;
pub(super) const TRACK: f32 = 0.18;
pub(super) const DISABLED: f32 = 0.45;
/// The strength of a hovered and of an open plate on the lens. Its text has
/// next to nothing to spare for ink, so a plate there leaves the ink instead:
/// darker under light text, lighter under dark, and the text only gains.
const LENS_PLATES: [f32; 2] = [0.14, 0.30];

// #############
// # The looks #
// #############

/// Everything a bar or a dock draws with while its window has glass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassBar {
    /// The bar's palette, the bare tint under it.
    pub bar: Palette,
    /// The same for what stands on a plate: all its text in the main ink.
    pub raised: Palette,
    /// The dock's: marks in the ink, never in the accent.
    pub dock: Palette,
    /// The bar's tint at its strength, and the dock's at its own.
    pub tint: Color,
    pub dock_tint: Color,
    /// The opaque ground of what opens out of the bar.
    pub core: Color,
    /// The lens's tint where nothing is written on it.
    pub thin: Option<Color>,
    /// The wash of light along a bar's head.
    pub sheen: Color,
    /// The plates: at rest, under the pointer, and open, held or pressed.
    pub rest: Color,
    pub hovered: Color,
    pub open: Color,
    pub finish: GlassFinish,
    /// The wash at the head of an island, which unlike the dock has text
    /// under it.
    pub island_sheen: Color,
    pub calls: GlassCalls,
    pub rings: DockRings,
}

/// What each call lays under a button's text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassCalls {
    pub error: CallShares,
    pub attention: CallShares,
    pub paused: CallShares,
}

/// What a call's plate is filled with, how much of it on the lane's side and
/// across from it, and the colour and strength of the breath over that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CallShares {
    pub colour: Color,
    pub plate: f32,
    pub weak: f32,
    pub breath_colour: Color,
    pub breath: f32,
}

/// What a bar and a dock of `material` on `ground` draw with over glass, the
/// person's accent being `accent`.
pub fn glass_bar(material: GlassMaterial, ground: Ground, accent: AccentChoice) -> GlassBar {
    static KEPT: [Last<(GlassMaterial, AccentChoice), GlassBar>; 6] = [const { Last::new() }; 6];
    KEPT[place(material, ground)].of((material, accent), || worked_out(material, ground, accent))
}

fn worked_out(material: GlassMaterial, ground: Ground, accent: AccentChoice) -> GlassBar {
    let tints = glass_tints(material, ground);
    let surface = tints.bar;
    let under_dock = GlassSurface { strength: tints.dock_strength, sheen: 0.0, ..surface };
    let drawn = glass_palettes(material, ground, accent).bar;
    let lens = matches!(material, GlassMaterial::Lens(_));
    let plate = if !lens { surface.ink } else { rounded(if runs_dark(&surface) { BLACK } else { WHITE }) }.to_color();
    let [hovered, open] = if lens { LENS_PLATES } else { [surface.hovered, surface.open] };
    let drawn_over = over_glass(&drawn, &surface);
    let bar = Palette { hover_veil: plate, plate_rest: plate.with_alpha(hovered / 2.0), ..drawn_over };
    // A lens gives an error and a pause a plate in their own colour, on which
    // that colour's mark would be lost: it takes the ink.
    let status = |colour: Color| if lens { bar.text_primary } else { colour };
    let raised = Palette {
        text_secondary: bar.text_primary,
        text_tertiary: bar.text_primary,
        status_critical: status(bar.status_critical),
        status_paused: status(bar.status_paused),
        ..bar
    };
    let finish = glass_finish(material, ground, &surface);
    // Dark text gains from any light over it, light text has room for the
    // bar's own wash alone.
    let island = if runs_dark(&surface) { finish.plate_sheen.alpha.min(surface.sheen) } else { finish.plate_sheen.alpha };
    let call = |colour: Color, hue: Color, (strong, weak, breath): (f32, f32, f32)| match lens {
        true => lens_call(hue, colour, open, &surface),
        false => call_shares(colour, &surface, (strong, weak, breath)),
    };
    let hues = [Palette::CORRIDOR.status_critical, accent.ramp().base.to_color(), Palette::CORRIDOR.status_paused];
    let [error, attention, paused] = hues;
    GlassBar {
        bar,
        raised,
        dock: on_dock(&drawn, &under_dock),
        tint: surface.tint.to_color().with_alpha(surface.strength),
        dock_tint: surface.tint.to_color().with_alpha(tints.dock_strength),
        core: if lens { lens_core(&surface) } else { tints.core.to_color() },
        thin: thin_lens(material, &surface),
        sheen: Color::from_rgb8(255, 255, 255).with_alpha(surface.sheen),
        rest: plate.with_alpha(hovered / 2.0),
        hovered: plate.with_alpha(hovered),
        open: plate.with_alpha(open),
        finish,
        island_sheen: finish.plate_sheen.with_alpha(island),
        calls: GlassCalls {
            error: call(raised.status_critical, error, (0.30, 0.06, 0.12)),
            attention: call(bar.accent, attention, {
                let wash = drawn.accent_open.alpha.max(0.13);
                (wash, wash, 0.12)
            }),
            paused: call(raised.status_paused, paused, (0.24, 0.05, 0.08)),
        },
        rings: dock_rings(hues, [hovered, open].map(|strength| plate.with_alpha(strength)), &under_dock),
    }
}

// ############
// # Palettes #
// ############

/// `drawn` for the bare tint of `surface`.
fn over_glass(drawn: &Palette, surface: &GlassSurface) -> Palette {
    let ink = surface.ink.to_color();
    let mark = |colour: Color| moved(colour, surface, MARK);
    Palette {
        meter_track: ink.with_alpha(TRACK),
        meter_fill: surface.second_ink.to_color(),
        stroke_subtle: ink.with_alpha(HAIRLINE),
        stroke_strong: ink.with_alpha(STRONG_LINE),
        text_disabled: ink.with_alpha(DISABLED),
        // The value of a busy reading is written in it.
        accent: moved(drawn.accent, surface, ON_PLATE),
        active_line: ink,
        status_critical: mark(drawn.status_critical),
        status_paused: mark(drawn.status_paused),
        logo: logo_in(&drawn.logo, mark),
        ..*drawn
    }
}

/// `drawn` for the dock's own strength of tint. Its tiles keep the opaque
/// colours, which their letters read on; a logo moves until it does too, from
/// one end of a tile to the other.
fn on_dock(drawn: &Palette, surface: &GlassSurface) -> Palette {
    let ink = surface.ink.to_color();
    let mark = |colour: Color| moved(colour, surface, MARK);
    let head = if drawn.is_light() { drawn.surface_raised } else { drawn.stroke_strong };
    let ends = [head, drawn.surface_control].map(|end| levels(Rgb8::from_color(end)));
    let on_tile = |colour: Color| {
        let reads = |shade: &Rgb8| ends.iter().all(|end| contrast(levels(*shade), *end) >= MARK);
        shades(Rgb8::from_color(colour), surface).find(reads).unwrap_or(surface.ink).to_color()
    };
    Palette {
        meter_track: ink.with_alpha(TRACK),
        text_secondary: ink,
        text_tertiary: ink,
        text_disabled: ink.with_alpha(DISABLED),
        accent: ink,
        active_line: ink,
        status_critical: mark(drawn.status_critical),
        status_paused: mark(drawn.status_paused),
        logo: logo_in(&drawn.logo, on_tile),
        ..*drawn
    }
}

/// Every ink of `logo` as `turned`.
fn logo_in(logo: &LogoInks, turned: impl Fn(Color) -> Color) -> LogoInks {
    LogoInks {
        brackets: turned(logo.brackets),
        bar: turned(logo.bar),
        motif: turned(logo.motif),
        petal_near: turned(logo.petal_near),
        petal_far: turned(logo.petal_far),
    }
}

/// `colour`, or its first shade toward the ink that keeps `ratio` on the tint
/// of `surface` over anything; the ink when none does.
fn moved(colour: Color, surface: &GlassSurface, ratio: f64) -> Color {
    let reads = |shade: &Rgb8| worst_kept(levels(*shade), surface) >= ratio;
    shades(Rgb8::from_color(colour), surface).find(reads).unwrap_or(surface.ink).to_color()
}
