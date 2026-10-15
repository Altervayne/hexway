//! From a theme choice to a palette. Curated accents are exact; a custom accent
//! derives its ramp, washes, glow, text-on-accent, and active line by fixed
//! rules, after the guards. The surfaces and the text come from a family or a
//! seed, clamped into their ranges at use. An accent the guards refuse on
//! the surfaces it would be drawn on is replaced by the Corridor accent, and
//! the refusal is returned.

// -- Crate Imports --
use super::color_math::{Rgb8, contrast_ratio};
use super::guards::{ThemeRefusal, accent_refusal_on};
use super::palette::{
    ACCENT_GLOW_ALPHA, ACCENT_OPEN_ALPHA, ACCENT_WASH_ALPHA, ACCENT_WASH_STRONG_ALPHA,
    Palette, TEXT_SELECTION_ALPHA,
};
use super::presets::AccentPreset;
use super::surfaces::{SurfaceChoice, paused_on, with_surfaces};

// Lightness steps of a derived accent ramp.
const HOVER_LIGHTNESS_STEP: f32 = 0.08;
const PRESSED_LIGHTNESS_STEP: f32 = -0.15;

// The lowest contrast text on an accent fill must reach.
pub(super) const MINIMUM_TEXT_ON_ACCENT_CONTRAST: f32 = 4.5;

// How close in lightness the accent may come to the primary text before the
// active line moves to the secondary text.
pub(super) const ACTIVE_LINE_LIGHTNESS_SEPARATION: f32 = 0.20;

// ################
// # Theme choice #
// ################

/// Where the accent comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccentChoice {
    Preset(AccentPreset),
    Custom(Rgb8),
}

/// What a theme is chosen from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeChoice {
    pub accent: AccentChoice,
    pub surfaces: SurfaceChoice,
    /// The primary text's seed; `None` keeps the kept text.
    pub text: Option<Rgb8>,
}

impl ThemeChoice {
    /// `accent` on the Warm surfaces with the kept text.
    #[cfg(test)]
    pub fn with_accent(accent: AccentChoice) -> ThemeChoice {
        ThemeChoice {
            accent,
            surfaces: SurfaceChoice::default(),
            text: None,
        }
    }
}

impl Palette {
    /// The palette for a choice, after the guards.
    pub fn resolve(choice: &ThemeChoice) -> (Palette, Vec<ThemeRefusal>) {
        let surfaces = with_surfaces(Palette::CORRIDOR, choice.surfaces, choice.text);
        let (accent, ramp) = match choice.accent {
            AccentChoice::Preset(preset) => {
                let ramp = preset.ramp();
                (ramp.base, ramp.exact_hover_and_pressed)
            }
            AccentChoice::Custom(accent) => (accent, None),
        };
        match accent_refusal_on(&surfaces, accent) {
            Some(refusal) => {
                let corridor = AccentPreset::Corridor.ramp();
                let palette =
                    palette_on(surfaces, corridor.base, corridor.exact_hover_and_pressed);
                (palette, vec![refusal])
            }
            None => (palette_on(surfaces, accent, ramp), Vec::new()),
        }
    }
}

/// The palette of a curated accent.
#[cfg(test)]
pub(super) fn preset_palette(preset: AccentPreset) -> Palette {
    let ramp = preset.ramp();
    palette_with_accent(ramp.base, ramp.exact_hover_and_pressed)
}

/// The Corridor surfaces and text with `accent` and everything derived from it.
/// `exact_ramp` replaces the derived hover and pressed values when given.
#[cfg(test)]
pub(super) fn palette_with_accent(accent: Rgb8, exact_ramp: Option<(Rgb8, Rgb8)>) -> Palette {
    palette_on(Palette::CORRIDOR, accent, exact_ramp)
}

/// `base`'s surfaces and text with `accent` and everything derived from it.
pub(super) fn palette_on(base: Palette, accent: Rgb8, exact_ramp: Option<(Rgb8, Rgb8)>) -> Palette {
    let accent_hsl = accent.to_hsl();
    let (hover, pressed) = exact_ramp.unwrap_or_else(|| {
        (
            accent_hsl.shifted_lightness(HOVER_LIGHTNESS_STEP).to_rgb8(),
            accent_hsl
                .shifted_lightness(PRESSED_LIGHTNESS_STEP)
                .to_rgb8(),
        )
    });
    let surface_base = Rgb8::from_color(base.surface_base);
    let on_accent = if contrast_ratio(surface_base, accent) >= MINIMUM_TEXT_ON_ACCENT_CONTRAST {
        base.surface_base
    } else {
        base.text_primary
    };
    let text_lightness = Rgb8::from_color(base.text_primary).to_hsl().lightness;
    let active_line =
        if (accent_hsl.lightness - text_lightness).abs() < ACTIVE_LINE_LIGHTNESS_SEPARATION {
            base.text_secondary
        } else {
            base.text_primary
        };
    let accent_color = accent.to_color();
    Palette {
        accent: accent_color,
        accent_hover: hover.to_color(),
        accent_pressed: pressed.to_color(),
        on_accent,
        accent_wash: accent_color.with_alpha(ACCENT_WASH_ALPHA),
        accent_wash_strong: accent_color.with_alpha(ACCENT_WASH_STRONG_ALPHA),
        accent_open: accent_color.with_alpha(ACCENT_OPEN_ALPHA),
        accent_glow: accent_color.with_alpha(ACCENT_GLOW_ALPHA),
        text_selection: accent_color.with_alpha(TEXT_SELECTION_ALPHA),
        status_paused: paused_on(Rgb8::from_color(base.surface_raised), accent_hsl),
        active_line,
        ..base
    }
}

