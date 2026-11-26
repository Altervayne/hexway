//! The logo's inks: the brackets, the bar, a module's motif and Hexpick's two
//! petal tones, derived from the accent as chosen, never from the accent as
//! drawn on a light ground. Corridor is the brand table exactly. On a light
//! ground every ink is held at a readable contrast on the raised surface, and
//! the petals step darker than the motif so the three tones stay apart.

// -- Crate Imports --
use super::color_math::{Hsl, Rgb8};
use super::ground::Ground;
use super::surfaces::readable_shade;
use crate::render::color::Color;

// The brand table.
const BRAND_BRACKETS: Rgb8 = Rgb8::new(0xDD, 0x6B, 0x0D);
const BRAND_BAR: Rgb8 = Rgb8::new(0xAC, 0x5C, 0x1A);
const BRAND_MOTIF: Rgb8 = Rgb8::new(0xF2, 0x8C, 0x28);
const BRAND_PETAL_NEAR: Rgb8 = Rgb8::new(0xF5, 0xA6, 0x5A);
const BRAND_PETAL_FAR: Rgb8 = Rgb8::new(0xF8, 0xC4, 0x8C);

// The steps from the accent, measured from the brand files.
const BRACKETS_LIGHTNESS_STEP: f32 = -0.094;
const BAR_LIGHTNESS_STEP: f32 = -0.165;
const BAR_SATURATION_SCALE: f32 = 0.83;
const PETAL_NEAR_STEP: f32 = 0.10;
const PETAL_FAR_STEP: f32 = 0.21;

/// The lowest contrast an ink keeps on the raised surface of a light ground,
/// and how far the bar sits below the brackets there.
const LIGHT_INK_CONTRAST: f32 = 3.0;
const LIGHT_BAR_SEPARATION: f32 = 0.06;

// #############
// # Logo inks #
// #############

/// The inks a logo is drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogoInks {
    pub brackets: Color,
    pub bar: Color,
    /// A module's own figure: Hexsnap's blades, Hexpick's centre cell.
    pub motif: Color,
    pub petal_near: Color,
    pub petal_far: Color,
}

impl LogoInks {
    /// The brand inks, as the shipped files draw them.
    pub const CORRIDOR: LogoInks = LogoInks {
        brackets: BRAND_BRACKETS.to_color(),
        bar: BRAND_BAR.to_color(),
        motif: BRAND_MOTIF.to_color(),
        petal_near: BRAND_PETAL_NEAR.to_color(),
        petal_far: BRAND_PETAL_FAR.to_color(),
    };

    /// The inks for `accent` as chosen, on `ground` over `raised`.
    /// `corridor` takes the brand table in place of the derived steps.
    pub fn derive(accent: Rgb8, corridor: bool, ground: Ground, raised: Rgb8) -> LogoInks {
        let hsl = accent.to_hsl();
        let [mut brackets, mut bar, mut motif, mut petal_near, mut petal_far] = if corridor {
            [BRAND_BRACKETS, BRAND_BAR, BRAND_MOTIF, BRAND_PETAL_NEAR, BRAND_PETAL_FAR]
        } else {
            [
                hsl.shifted_lightness(BRACKETS_LIGHTNESS_STEP).to_rgb8(),
                Hsl {
                    saturation: hsl.saturation * BAR_SATURATION_SCALE,
                    ..hsl
                }
                .shifted_lightness(BAR_LIGHTNESS_STEP)
                .to_rgb8(),
                accent,
                hsl.shifted_lightness(PETAL_NEAR_STEP).to_rgb8(),
                hsl.shifted_lightness(PETAL_FAR_STEP).to_rgb8(),
            ]
        };
        if ground == Ground::Light {
            brackets = readable_shade(brackets, raised, LIGHT_INK_CONTRAST);
            bar = readable_shade(bar, raised, LIGHT_INK_CONTRAST);
            motif = readable_shade(motif, raised, LIGHT_INK_CONTRAST);
            let lowest_bar = brackets.to_hsl().lightness - LIGHT_BAR_SEPARATION;
            let bar_hsl = bar.to_hsl();
            if bar_hsl.lightness > lowest_bar {
                bar = Hsl {
                    lightness: lowest_bar.max(0.0),
                    ..bar_hsl
                }
                .to_rgb8();
            }
            // Darker steps keep the petals readable and apart under the floor.
            let motif_hsl = motif.to_hsl();
            petal_near = motif_hsl.shifted_lightness(-PETAL_NEAR_STEP).to_rgb8();
            petal_far = motif_hsl.shifted_lightness(-PETAL_FAR_STEP).to_rgb8();
        }
        LogoInks {
            brackets: brackets.to_color(),
            bar: bar.to_color(),
            motif: motif.to_color(),
            petal_near: petal_near.to_color(),
            petal_far: petal_far.to_color(),
        }
    }
}
