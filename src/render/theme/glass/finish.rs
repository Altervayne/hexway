//! What lies on a material besides its tint: the rim round a plate, the wash
//! of light at its head, the line along a bar's inner edge and the smoked
//! dock's beam of light on the screen's edge.

// -- Crate Imports --
use super::super::ground::Ground;
use super::colour::{WHITE, levels, luminance, nudged, over, rounded};
use super::palettes::runs_dark;
use super::solver::{GlassMaterial, GlassSurface};
use crate::render::color::Color;

/// How wide a line of light and a plain one are, in DIPs.
const LIT: f32 = 1.5;
const PLAIN: f32 = 1.0;

/// How bright a lens is once its rim takes the full light. A darker one takes
/// less, down to a rim as faint as the frosted glass's: a white line round a
/// near black plate reads as a frame, not as an edge of glass.
const LIT_LENS: f64 = 0.10;

/// How the light falls on one material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassFinish {
    /// The rim's colour at a plate's top, along its sides and at its foot.
    pub rim: [Color; 3],
    /// The wash at the head of the dock and of an island.
    pub plate_sheen: Color,
    /// The line along a bar's inner edge, at its ends and in its middle.
    pub line: [Color; 2],
    pub line_width: f32,
    /// The light on the screen's edge under the dock, at its ends' side and
    /// in its middle.
    pub beam: Option<[Color; 2]>,
    /// The shadow the dock floats on, and the soft one close to it.
    pub shadows: [Color; 2],
}

fn ink(red: u8, green: u8, blue: u8, alpha: f32) -> Color {
    Color::from_rgb8(red, green, blue).with_alpha(alpha)
}

fn white(alpha: f32) -> Color {
    ink(255, 255, 255, alpha)
}

/// The finish of `material` on `ground`, its bar tinted as `bar` is.
pub(super) fn glass_finish(material: GlassMaterial, ground: Ground, bar: &GlassSurface) -> GlassFinish {
    let (light, dark) = (matches!(ground, Ground::Light), matches!(ground, Ground::Dark));
    let sheen = if light { 0.3 } else { 0.09 };
    let shadows = if light { [ink(48, 32, 16, 0.26), ink(48, 32, 16, 0.16)] } else { [ink(0, 0, 0, 0.42), ink(0, 0, 0, 0.26)] };
    match material {
        GlassMaterial::Frosted => GlassFinish {
            rim: if dark { [white(0.46), white(0.15), white(0.20)] } else { [white(1.0), white(0.6), white(0.75)] },
            plate_sheen: white(sheen),
            line: if dark { [white(0.15), white(0.22)] } else { [ink(0x3A, 0x3A, 0x40, 0.14), ink(0x3A, 0x3A, 0x40, 0.20)] },
            line_width: PLAIN,
            beam: None,
            shadows,
        },
        GlassMaterial::Smoked => GlassFinish {
            rim: if dark {
                [ink(255, 226, 196, 0.38), ink(255, 220, 186, 0.12), ink(255, 190, 120, 0.10)]
            } else {
                [ink(255, 248, 236, 0.95), ink(255, 252, 246, 0.60), ink(255, 240, 220, 0.50)]
            },
            plate_sheen: white(sheen),
            line: if dark { [ink(0xAC, 0x5C, 0x1A, 0.28), ink(0xFF, 0x9F, 0x45, 1.0)] } else { [ink(0xA3, 0x4C, 0x08, 0.55), ink(0xB9, 0x52, 0x0A, 1.0)] },
            line_width: LIT,
            beam: Some(if dark { [ink(0xAC, 0x5C, 0x1A, 1.0), ink(0xFF, 0xA2, 0x4A, 1.0)] } else { [ink(0xB0, 0x54, 0x0A, 1.0), ink(0xC2, 0x56, 0x0A, 1.0)] }),
            shadows,
        },
        GlassMaterial::Lens(_) => {
            let tint = levels(bar.tint);
            let lit = (luminance(tint) / LIT_LENS).min(1.0) as f32;
            let rim = |share: f64, [faint, full]: [f32; 2]| rounded(over(WHITE, share, tint)).to_color().with_alpha(faint + (full - faint) * lit);
            GlassFinish {
                rim: [rim(0.7, [0.46, 0.95]), rim(0.35, [0.30, 0.6]), rim(0.5, [0.30, 0.7])],
                plate_sheen: white(0.16),
                line: [bar.ink.to_color().with_alpha(0.0), bar.ink.to_color().with_alpha(0.9)],
                line_width: PLAIN,
                beam: None,
                shadows,
            }
        }
    }
}

/// The opaque ground of what opens out of a lens: its own tint, a shade
/// away from its ink.
pub(super) fn lens_core(bar: &GlassSurface) -> Color {
    const LIGHTER: f64 = 0.02;
    const DEEPER: f64 = -0.09;
    rounded(nudged(levels(bar.tint), if runs_dark(bar) { DEEPER } else { LIGHTER })).to_color()
}

/// The lens where nothing is written on it: a shade deeper and far clearer.
pub(super) fn thin_lens(material: GlassMaterial, bar: &GlassSurface) -> Option<Color> {
    const DEEPER: f64 = -0.08;
    const CLEARER: f32 = 0.62;
    matches!(material, GlassMaterial::Lens(_))
        .then(|| rounded(nudged(levels(bar.tint), DEEPER)).to_color().with_alpha(bar.strength * CLEARER))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::solver::GlassMaterial;
    use super::super::bar::glass_bar;
    use crate::render::theme::{AccentChoice, AccentPreset, Ground, Rgb8};

    fn rim_of(lens: Rgb8) -> [f32; 3] {
        glass_bar(GlassMaterial::Lens(lens), Ground::Dark, AccentChoice::Preset(AccentPreset::Corridor)).finish.rim.map(|part| part.alpha)
    }

    #[test]
    fn a_near_black_lens_has_a_faint_rim_and_a_bright_one_the_full_light() {
        let dark = rim_of(Rgb8::new(0x15, 0x02, 0x24));
        assert!(dark[0] < 0.5 && dark[1] < 0.35 && dark[2] < 0.35, "{dark:?}");
        assert_eq!(rim_of(Rgb8::new(0x15, 0x46, 0xFF)), [0.95, 0.6, 0.7]);
    }
}
