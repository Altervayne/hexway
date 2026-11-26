//! The curated accents, as an exact table. Presets never go through the custom
//! derivation for their base value, so the kept hexes stay exact to the bit;
//! only Corridor carries a hand-set hover and pressed ramp and a hand-set
//! light value. Every other accent takes the light rule in `derive`.

// -- Crate Imports --
use super::color_math::Rgb8;
use crate::render::Color;

// ##################
// # Accent presets #
// ##################

/// A curated accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccentPreset {
    Corridor,
    Signal,
    Ion,
    Verdant,
    Nebula,
    Mono,
}

/// An accent's base value and, when it has them, its exact hover and pressed
/// values on dark and its exact value on light.
pub(super) struct AccentRamp {
    pub(super) base: Rgb8,
    pub(super) exact_hover_and_pressed: Option<(Rgb8, Rgb8)>,
    pub(super) exact_light: Option<Rgb8>,
}

impl AccentRamp {
    /// A ramp derived wholly from `base`.
    pub(super) fn derived(base: Rgb8) -> AccentRamp {
        AccentRamp {
            base,
            exact_hover_and_pressed: None,
            exact_light: None,
        }
    }
}

impl AccentPreset {
    #[cfg(test)]
    pub const ALL: [AccentPreset; 6] = [
        AccentPreset::Corridor,
        AccentPreset::Signal,
        AccentPreset::Ion,
        AccentPreset::Verdant,
        AccentPreset::Nebula,
        AccentPreset::Mono,
    ];

    /// The accent's own colour, as its swatch shows it.
    pub fn swatch(self) -> Color {
        self.ramp().base.to_color()
    }

    pub(super) fn ramp(self) -> AccentRamp {
        let derived = AccentRamp::derived;
        match self {
            AccentPreset::Corridor => AccentRamp {
                base: Rgb8::new(0xF2, 0x8C, 0x28),
                exact_hover_and_pressed: Some((
                    Rgb8::new(0xFF, 0x9F, 0x45),
                    Rgb8::new(0xC4, 0x6A, 0x12),
                )),
                exact_light: Some(Rgb8::new(0xB0, 0x54, 0x0A)),
            },
            AccentPreset::Signal => derived(Rgb8::new(0xE6, 0xB8, 0x3C)),
            AccentPreset::Ion => derived(Rgb8::new(0x3C, 0xC4, 0xD8)),
            AccentPreset::Verdant => derived(Rgb8::new(0x4C, 0xC3, 0x8A)),
            AccentPreset::Nebula => derived(Rgb8::new(0x9B, 0x7B, 0xF2)),
            AccentPreset::Mono => derived(Rgb8::new(0xD8, 0xD2, 0xC8)),
        }
    }
}
