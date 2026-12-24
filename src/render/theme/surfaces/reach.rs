//! The lightness searches of the surfaces module: the lightness of a hue
//! nearest the ground that still reaches a contrast on a surface, and the
//! alert and paused colours built on it. On a dark ground the search runs up
//! from dark; on a light ground it runs down from light.

// -- Crate Imports --
use super::super::color_math::{Hsl, Rgb8, contrast_ratio, hue_distance_degrees};
use super::super::ground::Ground;
use super::super::guards::GREY_SATURATION;
use crate::render::color::Color;

/// How finely a token's lightness is searched.
pub(in crate::render::theme) const LIGHTNESS_STEPS: u32 = 200;
/// The alert's hue and saturation, whatever the surfaces.
const CRITICAL_HUE: f32 = 9.0;
const CRITICAL_SATURATION: f32 = 0.72;
const CRITICAL_CONTRAST: f32 = 4.5;
/// The paused call's hue and saturation, the hue it moves to beside a blue
/// accent, how near the accent's hue the blue may sit before it moves, and
/// its contrast on the raised surface.
const PAUSED_HUE: f32 = 212.0;
const PAUSED_AWAY_HUE: f32 = 272.0;
const PAUSED_SATURATION: f32 = 0.45;
pub(in crate::render::theme) const PAUSED_ACCENT_DISTANCE: f32 = 40.0;
pub(in crate::render::theme) const PAUSED_CONTRAST: f32 = 4.5;
/// The lightness range the alert and the paused call are searched in.
const CALL_LIGHTNESS: (f32, f32) = (0.30, 0.80);

/// The alert colour for `raised` on `ground`: its hue and saturation, at the
/// lightness from 0.30 to 0.80 nearest the ground that reaches its contrast.
pub(in crate::render::theme) fn critical_on(raised: Rgb8, ground: Ground) -> Color {
    let alert = Hsl {
        hue: CRITICAL_HUE,
        saturation: CRITICAL_SATURATION,
        lightness: 0.5,
    };
    reaching_on(ground, alert, raised, CRITICAL_CONTRAST, CALL_LIGHTNESS)
}

/// The paused call's hue beside `accent`: the blue, or the lavender when the
/// accent's hue sits nearer the blue than the distance allows and the
/// lavender is farther from it. A grey accent never moves it.
pub(in crate::render::theme) fn paused_hue(accent: Hsl) -> f32 {
    let from = |hue: f32| hue_distance_degrees(accent.hue, hue);
    let near = accent.saturation >= GREY_SATURATION && from(PAUSED_HUE) < PAUSED_ACCENT_DISTANCE;
    if near && from(PAUSED_AWAY_HUE) > from(PAUSED_HUE) { PAUSED_AWAY_HUE } else { PAUSED_HUE }
}

/// The paused call's colour on `raised` beside `accent` on `ground`: its hue
/// at the lightness from 0.30 to 0.80 nearest the ground that reaches its
/// contrast.
pub(in crate::render::theme) fn paused_on(raised: Rgb8, accent: Hsl, ground: Ground) -> Color {
    let paused = Hsl {
        hue: paused_hue(accent),
        saturation: PAUSED_SATURATION,
        lightness: 0.5,
    };
    reaching_on(ground, paused, raised, PAUSED_CONTRAST, CALL_LIGHTNESS)
}

/// `colour` kept exactly when it reaches `contrast` on `surface`, else the
/// lightest shade of its hue and saturation below it that does.
pub(in crate::render::theme) fn readable_shade(colour: Rgb8, surface: Rgb8, contrast: f32) -> Rgb8 {
    if contrast_ratio(colour, surface) >= contrast {
        return colour;
    }
    let hsl = colour.to_hsl();
    Rgb8::from_color(highest_reaching(hsl, surface, contrast, (0.0, hsl.lightness)))
}

/// The search `ground` takes: the lowest reaching lightness on dark, the
/// highest on light.
pub(super) fn reaching_on(
    ground: Ground,
    colour: Hsl,
    surface: Rgb8,
    contrast: f32,
    range: (f32, f32),
) -> Color {
    match ground {
        Ground::Dark => lowest_reaching(colour, surface, contrast, range),
        Ground::Light => highest_reaching(colour, surface, contrast, range),
    }
}

/// `colour` at the lowest lightness in `range` whose contrast on `surface`
/// reaches `contrast`, searched in even steps; the range's top when none
/// does.
pub(super) fn lowest_reaching(
    colour: Hsl,
    surface: Rgb8,
    contrast: f32,
    (low, high): (f32, f32),
) -> Color {
    (0..=LIGHTNESS_STEPS)
        .map(|step| low + (high - low) * step as f32 / LIGHTNESS_STEPS as f32)
        .map(|lightness| Hsl { lightness, ..colour }.to_rgb8())
        .find(|candidate| contrast_ratio(*candidate, surface) >= contrast)
        .unwrap_or_else(|| Hsl { lightness: high, ..colour }.to_rgb8())
        .to_color()
}

/// `colour` at the highest lightness in `range` whose contrast on `surface`
/// reaches `contrast`, searched in even steps; the range's bottom when none
/// does.
pub(super) fn highest_reaching(
    colour: Hsl,
    surface: Rgb8,
    contrast: f32,
    (low, high): (f32, f32),
) -> Color {
    (0..=LIGHTNESS_STEPS)
        .map(|step| high - (high - low) * step as f32 / LIGHTNESS_STEPS as f32)
        .map(|lightness| Hsl { lightness, ..colour }.to_rgb8())
        .find(|candidate| contrast_ratio(*candidate, surface) >= contrast)
        .unwrap_or_else(|| Hsl { lightness: low, ..colour }.to_rgb8())
        .to_color()
}
