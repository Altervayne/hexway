//! Colour for the glass solver, in levels from 0 to 255 that need not be
//! whole: blending in sRGB as the compositor does it, the WCAG contrast of
//! what a blend gives, and lightness moved in OKLCH, where a hue keeps.

// -- Crate Imports --
use super::super::color_math::Rgb8;

/// Red, green and blue, each from 0 to 255.
pub(super) type Levels = [f64; 3];

pub(super) const WHITE: Levels = [255.0; 3];
pub(super) const BLACK: Levels = [0.0; 3];

// Lightness is kept off pure black and white, where a hue is lost.
const DARKEST: f64 = 0.05;
const LIGHTEST: f64 = 0.98;
// How finely chroma gives way until a colour is inside sRGB, and how far past
// its edge still counts as inside.
const CHROMA_STEP: f64 = 0.004;
const GAMUT_SLACK: f64 = 0.0005;

pub(super) fn levels(colour: Rgb8) -> Levels {
    [colour.red, colour.green, colour.blue].map(f64::from)
}

pub(super) fn rounded(colour: Levels) -> Rgb8 {
    let [red, green, blue] = colour.map(|level| level.clamp(0.0, 255.0).round() as u8);
    Rgb8::new(red, green, blue)
}

/// `top` at `strength` over `under`.
pub(super) fn over(top: Levels, strength: f64, under: Levels) -> Levels {
    std::array::from_fn(|index| top[index] * strength + under[index] * (1.0 - strength))
}

// ############
// # Contrast #
// ############

fn linear(level: f64) -> f64 {
    let value = level / 255.0;
    if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
}

fn gamma(value: f64) -> f64 {
    255.0 * if value <= 0.0031308 { value * 12.92 } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 }
}

pub(super) fn luminance(colour: Levels) -> f64 {
    let [red, green, blue] = colour.map(linear);
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

pub(super) fn contrast(first: Levels, second: Levels) -> f64 {
    let (first, second) = (luminance(first), luminance(second));
    (first.max(second) + 0.05) / (first.min(second) + 0.05)
}

// #############
// # Lightness #
// #############

/// Lightness, chroma and hue in OKLCH.
pub(super) fn to_lch(colour: Levels) -> [f64; 3] {
    let [red, green, blue] = colour.map(linear);
    let long = (0.4122214708 * red + 0.5363325363 * green + 0.0514459929 * blue).cbrt();
    let medium = (0.2119034982 * red + 0.6806995451 * green + 0.1073969566 * blue).cbrt();
    let short = (0.0883024619 * red + 0.2817188376 * green + 0.6299787005 * blue).cbrt();
    let across = 1.9779984951 * long - 2.428592205 * medium + 0.4505937099 * short;
    let along = 0.0259040371 * long + 0.7827717662 * medium - 0.808675766 * short;
    let lightness = 0.2104542553 * long + 0.793617785 * medium - 0.0040720468 * short;
    [lightness, across.hypot(along), along.atan2(across)]
}

/// The colour of an OKLCH lightness, chroma and hue, its chroma lowered until
/// sRGB holds it.
pub(super) fn from_lch([lightness, chroma, hue]: [f64; 3]) -> Levels {
    let convert = |chroma: f64| {
        let (across, along) = (chroma * hue.cos(), chroma * hue.sin());
        let long = (lightness + 0.3963377774 * across + 0.2158037573 * along).powi(3);
        let medium = (lightness - 0.1055613458 * across - 0.0638541728 * along).powi(3);
        let short = (lightness - 0.0894841775 * across - 1.291485548 * along).powi(3);
        [
            4.0767416621 * long - 3.3077115913 * medium + 0.2309699292 * short,
            -1.2684380046 * long + 2.6097574011 * medium - 0.3413193965 * short,
            -0.0041960863 * long - 0.7034186147 * medium + 1.707614701 * short,
        ]
    };
    let finish = |colour: Levels| colour.map(|value| gamma(value.clamp(0.0, 1.0)));
    let mut chroma = chroma;
    while chroma >= 0.0 {
        let colour = convert(chroma);
        if colour.iter().all(|value| (-GAMUT_SLACK..1.0 + GAMUT_SLACK).contains(value)) {
            return finish(colour);
        }
        chroma -= CHROMA_STEP;
    }
    finish(convert(0.0))
}

/// How far apart two colours look, in OKLAB: 0.02 is just seen side by side.
pub(super) fn apart(first: Levels, second: Levels) -> f64 {
    let point = |colour: Levels| {
        let [lightness, chroma, hue] = to_lch(colour);
        [lightness, chroma * hue.cos(), chroma * hue.sin()]
    };
    let (first, second) = (point(first), point(second));
    (0..3).map(|index| (first[index] - second[index]).powi(2)).sum::<f64>().sqrt()
}

/// `colour` with its lightness moved by `step`, its hue kept.
pub(super) fn nudged(colour: Levels, step: f64) -> Levels {
    let [lightness, chroma, hue] = to_lch(colour);
    from_lch([(lightness + step).clamp(DARKEST, LIGHTEST), chroma, hue])
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{from_lch, levels, to_lch};
    use crate::render::theme::Rgb8;

    #[test]
    fn a_colour_survives_the_trip_through_lightness_and_hue() {
        for picked in [Rgb8::new(242, 140, 40), Rgb8::new(47, 91, 216), Rgb8::new(16, 16, 16), Rgb8::new(243, 235, 221)] {
            let (there, back) = (levels(picked), from_lch(to_lch(levels(picked))));
            assert!(back.iter().zip(there).all(|(a, b)| (a - b).abs() < 0.05), "{picked:?}: {back:?}");
        }
    }
}
