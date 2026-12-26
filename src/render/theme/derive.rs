//! From a theme choice to a palette. Curated accents are exact; a custom accent
//! derives its ramp, washes, text-on-accent, and active line by fixed
//! rules, after the guards. The surfaces and the text come from a family or a
//! seed of the choice's ground, clamped into their ranges at use. On a light
//! ground the accent is drawn as a shade deep enough to read on the raised
//! surface. An accent the guards refuse on the surfaces it would be drawn on
//! is replaced by the Corridor accent, and the refusal is returned.

// -- Crate Imports --
use super::color_math::{Rgb8, contrast_ratio};
use super::ground::Ground;
use super::guards::{ThemeRefusal, accent_refusal_on};
use super::logo_inks::LogoInks;
use super::palette::{
    ACCENT_OPEN_ALPHA, ACCENT_WASH_ALPHA, ACCENT_WASH_STRONG_ALPHA, Palette, TEXT_SELECTION_ALPHA,
};
use super::presets::{AccentPreset, AccentRamp};
use super::surfaces::{SurfaceChoice, paused_on, readable_shade, with_surfaces};
use super::written_inks::WrittenInks;

// Lightness steps of a derived accent ramp: brighter and darker on dark, and
// both away from the ground on light.
const HOVER_LIGHTNESS_STEP: f32 = 0.08;
const PRESSED_LIGHTNESS_STEP: f32 = -0.15;
const LIGHT_HOVER_LIGHTNESS_STEP: f32 = -0.05;
const LIGHT_PRESSED_LIGHTNESS_STEP: f32 = -0.10;

// The contrast on raised the accent drawn on a light ground reaches.
const LIGHT_ACCENT_CONTRAST: f32 = 4.5;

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

impl AccentChoice {
    pub(super) fn ramp(self) -> AccentRamp {
        match self {
            AccentChoice::Preset(preset) => preset.ramp(),
            AccentChoice::Custom(accent) => AccentRamp::derived(accent),
        }
    }
}

/// What a theme is chosen from. `surfaces` and `text` are the ground's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeChoice {
    pub accent: AccentChoice,
    pub ground: Ground,
    pub surfaces: SurfaceChoice,
    /// The primary text's seed; `None` keeps the ground's own text.
    pub text: Option<Rgb8>,
}

impl ThemeChoice {
    /// `accent` on the Warm surfaces with the kept text.
    #[cfg(test)]
    pub fn with_accent(accent: AccentChoice) -> ThemeChoice {
        ThemeChoice {
            accent,
            ground: Ground::Dark,
            surfaces: SurfaceChoice::default(),
            text: None,
        }
    }
}

impl Palette {
    /// The palette for a choice, after the guards.
    pub fn resolve(choice: &ThemeChoice) -> (Palette, Vec<ThemeRefusal>) {
        let surfaces = with_surfaces(choice.ground, choice.surfaces, choice.text);
        match accent_refusal_on(&surfaces, choice.accent) {
            Some(refusal) => {
                let corridor = AccentChoice::Preset(AccentPreset::Corridor);
                (palette_on(surfaces, choice.ground, corridor), vec![refusal])
            }
            None => (palette_on(surfaces, choice.ground, choice.accent), Vec::new()),
        }
    }
}

/// The palette of a curated accent on the Corridor surfaces.
#[cfg(test)]
pub(super) fn preset_palette(preset: AccentPreset) -> Palette {
    palette_on(Palette::CORRIDOR, Ground::Dark, AccentChoice::Preset(preset))
}

/// The accent drawn on `ground` over `raised`: the accent itself on dark; on
/// light its exact light value, or the accent, kept when it already reads on
/// raised, else the lightest shade of it that does.
pub(super) fn drawn_accent(accent: AccentChoice, ground: Ground, raised: Rgb8) -> Rgb8 {
    let ramp = accent.ramp();
    match ground {
        Ground::Dark => ramp.base,
        Ground::Light => readable_shade(ramp.exact_light.unwrap_or(ramp.base), raised, LIGHT_ACCENT_CONTRAST),
    }
}

/// `base`'s surfaces and text on `ground` with `accent` and everything
/// derived from it.
pub(super) fn palette_on(base: Palette, ground: Ground, accent: AccentChoice) -> Palette {
    let ramp = accent.ramp();
    let raised = Rgb8::from_color(base.surface_raised);
    let drawn = drawn_accent(accent, ground, raised);
    let accent_hsl = drawn.to_hsl();
    let (hover_step, pressed_step, exact_ramp) = match ground {
        Ground::Dark => (HOVER_LIGHTNESS_STEP, PRESSED_LIGHTNESS_STEP, ramp.exact_hover_and_pressed),
        Ground::Light => (LIGHT_HOVER_LIGHTNESS_STEP, LIGHT_PRESSED_LIGHTNESS_STEP, None),
    };
    let (hover, pressed) = exact_ramp.unwrap_or_else(|| {
        (
            accent_hsl.shifted_lightness(hover_step).to_rgb8(),
            accent_hsl.shifted_lightness(pressed_step).to_rgb8(),
        )
    });
    // The surface ink on an accent fill: the base on dark, the raised surface
    // on light, where the accent is set to read against raised.
    let surface_ink = match ground {
        Ground::Dark => base.surface_base,
        Ground::Light => base.surface_raised,
    };
    let on_accent =
        if contrast_ratio(Rgb8::from_color(surface_ink), drawn) >= MINIMUM_TEXT_ON_ACCENT_CONTRAST {
            surface_ink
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
    let accent_color = drawn.to_color();
    let corridor = accent == AccentChoice::Preset(AccentPreset::Corridor);
    Palette {
        accent: accent_color,
        accent_hover: hover.to_color(),
        accent_pressed: pressed.to_color(),
        on_accent,
        accent_wash: accent_color.with_alpha(ACCENT_WASH_ALPHA),
        accent_wash_strong: accent_color.with_alpha(ACCENT_WASH_STRONG_ALPHA),
        accent_open: accent_color.with_alpha(ACCENT_OPEN_ALPHA),
        text_selection: accent_color.with_alpha(TEXT_SELECTION_ALPHA),
        status_paused: paused_on(raised, accent_hsl, ground),
        active_line,
        logo: LogoInks::derive(ramp.base, corridor, ground, raised),
        written: WrittenInks::plain(accent_color, &base),
        ..base
    }
}
