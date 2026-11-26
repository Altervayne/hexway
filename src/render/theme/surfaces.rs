//! The surfaces and the text a palette is drawn on: a curated family of its
//! ground, or a surface seed and a text seed, each clamped into the range of
//! its ground that keeps every rule readable. A seed derives its ramp by fixed
//! lightness steps, keeping its hue and saturation; the text tokens under the
//! primary text take the lightness nearest the ground that still reaches
//! their contrast on the raised surface. Clamping happens here, at use: the
//! value a file holds is never changed.

mod families;
mod reach;

// -- Crate Imports --
use self::families::{DAYLIGHT, FOG, GRAPHITE, PARCHMENT, VOID, family};
use self::reach::{critical_on, reaching_on};
use super::color_math::{Hsl, Rgb8};
use super::ground::Ground;
use super::palette::{HOVER_VEIL_ON_PLATE, HOVER_VEIL_ON_SURFACE, Palette, SCRIM_ALPHA};

#[cfg(test)]
pub(super) use self::reach::{LIGHTNESS_STEPS, paused_hue};
pub(super) use self::reach::{PAUSED_ACCENT_DISTANCE, PAUSED_CONTRAST, paused_on, readable_shade};

/// The darkest and lightest a surface seed may be, and how colourful, on
/// each ground.
pub const SURFACE_LIGHTNESS: (f32, f32) = (0.0, 0.12);
pub const SURFACE_LIGHTNESS_LIGHT: (f32, f32) = (0.88, 1.0);
pub const SURFACE_CHROMA: f32 = 0.12;
/// The range a text seed is held in on each ground.
pub const TEXT_LIGHTNESS: (f32, f32) = (0.86, 0.94);
pub const TEXT_LIGHTNESS_LIGHT: (f32, f32) = (0.06, 0.16);
pub const TEXT_CHROMA: f32 = 0.06;

/// The contrasts on the raised surface the derived text tokens reach.
const SECONDARY_CONTRAST: f32 = 7.0;
const TERTIARY_CONTRAST: f32 = 4.5;
const DISABLED_CONTRAST: f32 = 2.5;
const METER_FILL_CONTRAST: f32 = 3.7;

/// A curated set of surfaces. Warm, Graphite and Void are dark; Parchment,
/// Fog and Daylight are light.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceFamily {
    Warm,
    Graphite,
    Void,
    Parchment,
    #[cfg_attr(not(test), expect(dead_code, reason = "no setting names a light family yet"))]
    Fog,
    #[cfg_attr(not(test), expect(dead_code, reason = "no setting names a light family yet"))]
    Daylight,
}

impl SurfaceFamily {
    #[cfg(test)]
    pub const LIGHT: [SurfaceFamily; 3] =
        [SurfaceFamily::Parchment, SurfaceFamily::Fog, SurfaceFamily::Daylight];

    /// The ground the family's surfaces sit on.
    pub fn ground(self) -> Ground {
        match self {
            SurfaceFamily::Warm | SurfaceFamily::Graphite | SurfaceFamily::Void => Ground::Dark,
            SurfaceFamily::Parchment | SurfaceFamily::Fog | SurfaceFamily::Daylight => Ground::Light,
        }
    }

    /// The family a ground's palette starts from.
    pub fn default_on(ground: Ground) -> SurfaceFamily {
        match ground {
            Ground::Dark => SurfaceFamily::Warm,
            Ground::Light => SurfaceFamily::Parchment,
        }
    }
}

/// Where the surfaces come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceChoice {
    Family(SurfaceFamily),
    Seed(Rgb8),
}

impl Default for SurfaceChoice {
    fn default() -> SurfaceChoice {
        SurfaceChoice::Family(SurfaceFamily::Warm)
    }
}

/// A seed held inside a lightness range and under a chroma, hue kept; a
/// seed already inside is used exactly as written.
fn clamped(seed: Rgb8, (darkest, lightest): (f32, f32), chroma: f32) -> Rgb8 {
    let hsl = seed.to_hsl();
    let lightness = hsl.lightness.clamp(darkest, lightest);
    let room = 1.0 - (2.0 * lightness - 1.0).abs();
    let saturation = if room <= f32::EPSILON {
        0.0
    } else {
        hsl.saturation.min(chroma / room)
    };
    if lightness == hsl.lightness && saturation == hsl.saturation {
        return seed;
    }
    Hsl {
        hue: hsl.hue,
        saturation,
        lightness,
    }
    .to_rgb8()
}

/// The surface seed actually used for `seed` on `ground`.
pub fn clamp_surface_seed(seed: Rgb8, ground: Ground) -> Rgb8 {
    let range = match ground {
        Ground::Dark => SURFACE_LIGHTNESS,
        Ground::Light => SURFACE_LIGHTNESS_LIGHT,
    };
    clamped(seed, range, SURFACE_CHROMA)
}

/// The text seed actually used for `seed` on `ground`.
pub fn clamp_text_seed(seed: Rgb8, ground: Ground) -> Rgb8 {
    let range = match ground {
        Ground::Dark => TEXT_LIGHTNESS,
        Ground::Light => TEXT_LIGHTNESS_LIGHT,
    };
    clamped(seed, range, TEXT_CHROMA)
}

/// The ground's base palette with its surfaces and text taken from
/// `surfaces` and `text`. A family of the other ground cannot come from a
/// file; it falls back to the ground's own default.
pub(super) fn with_surfaces(ground: Ground, surfaces: SurfaceChoice, text: Option<Rgb8>) -> Palette {
    let surfaces = match surfaces {
        SurfaceChoice::Family(family) if family.ground() != ground => {
            debug_assert!(family.ground() == ground, "{family:?} drawn on the {ground:?} ground");
            SurfaceChoice::Family(SurfaceFamily::default_on(ground))
        }
        surfaces => surfaces,
    };
    let base = ground.base();
    let mut palette = match surfaces {
        SurfaceChoice::Family(SurfaceFamily::Warm) => base,
        SurfaceChoice::Family(SurfaceFamily::Graphite) => family(base, GRAPHITE, ground),
        SurfaceChoice::Family(SurfaceFamily::Void) => family(base, VOID, ground),
        SurfaceChoice::Family(SurfaceFamily::Parchment) => family(base, PARCHMENT, ground),
        SurfaceChoice::Family(SurfaceFamily::Fog) => family(base, FOG, ground),
        SurfaceChoice::Family(SurfaceFamily::Daylight) => family(base, DAYLIGHT, ground),
        SurfaceChoice::Seed(seed) => seeded(base, clamp_surface_seed(seed, ground), ground),
    };
    // Warm's text tokens and alert are kept by hand; every light palette
    // derives its own.
    let light = ground == Ground::Light;
    let derive_text = light || text.is_some() || matches!(surfaces, SurfaceChoice::Seed(_));
    if let Some(seed) = text {
        palette.text_primary = clamp_text_seed(seed, ground).to_color();
    }
    if derive_text {
        derive_text_tokens(&mut palette, ground);
    }
    if light || surfaces != SurfaceChoice::Family(SurfaceFamily::Warm) {
        palette.status_critical = critical_on(Rgb8::from_color(palette.surface_raised), ground);
    }
    palette.texture_dot = palette.text_primary.with_alpha(base.texture_dot.alpha);
    palette.scrim = palette.surface_base.with_alpha(SCRIM_ALPHA);
    palette
}

/// How far each of a seed's surfaces sits from it in lightness.
struct SeedSteps {
    raised: f32,
    control: f32,
    pressed: f32,
    raised_top: f32,
    raised_bottom: f32,
    meter_track: f32,
    stroke_subtle: f32,
    stroke_strong: f32,
}

/// On dark every surface climbs from the seed. On light raised climbs and
/// the rest step down, set so Parchment's base as a seed lands on Parchment.
const DARK_SEED_STEPS: SeedSteps = SeedSteps {
    raised: 0.025,
    control: 0.06,
    pressed: 0.09,
    raised_top: 0.037,
    raised_bottom: 0.013,
    meter_track: 0.07,
    stroke_subtle: 0.12,
    stroke_strong: 0.20,
};
const LIGHT_SEED_STEPS: SeedSteps = SeedSteps {
    raised: 0.035,
    control: -0.045,
    pressed: -0.10,
    raised_top: 0.047,
    raised_bottom: 0.023,
    meter_track: -0.055,
    stroke_subtle: -0.13,
    stroke_strong: -0.31,
};

/// The palette on surfaces derived from `seed`, already clamped.
fn seeded(base: Palette, seed: Rgb8, ground: Ground) -> Palette {
    let steps = match ground {
        Ground::Dark => &DARK_SEED_STEPS,
        Ground::Light => &LIGHT_SEED_STEPS,
    };
    let hsl = seed.to_hsl();
    let at = |by: f32| hsl.shifted_lightness(by).to_rgb8().to_color();
    let mut palette = Palette {
        surface_base: seed.to_color(),
        surface_raised: at(steps.raised),
        surface_control: at(steps.control),
        surface_pressed: at(steps.pressed),
        raised_top: at(steps.raised_top),
        raised_bottom: at(steps.raised_bottom),
        meter_track: at(steps.meter_track),
        stroke_subtle: at(steps.stroke_subtle),
        stroke_strong: at(steps.stroke_strong),
        ..base
    };
    plates(&mut palette, seed, ground);
    palette
}

/// Start's plates and the hover veil, from the base: the veil is set so it
/// lands on the control colour over the base, and the hovered plate is what
/// it makes over a resting one. Plates rise from a dark base and recess
/// into a light one.
fn plates(palette: &mut Palette, surface: Rgb8, ground: Ground) {
    let (rest_step, pressed_step) = match ground {
        Ground::Dark => (0.04, 0.10),
        Ground::Light => (-0.035, -0.08),
    };
    let hsl = surface.to_hsl();
    let plate_rest = hsl.shifted_lightness(rest_step).to_rgb8();
    let control = Rgb8::from_color(palette.surface_control);
    let veil = |under: u8, target: u8| {
        let value = f32::from(under) + (f32::from(target) - f32::from(under)) / HOVER_VEIL_ON_SURFACE;
        value.clamp(0.0, 255.0).round() as u8
    };
    let veil = Rgb8::new(
        veil(surface.red, control.red),
        veil(surface.green, control.green),
        veil(surface.blue, control.blue),
    );
    let over = |under: u8, veil: u8| {
        let value = f32::from(under) + (f32::from(veil) - f32::from(under)) * HOVER_VEIL_ON_PLATE;
        value.round() as u8
    };
    palette.plate_rest = plate_rest.to_color();
    palette.plate_hover = Rgb8::new(
        over(plate_rest.red, veil.red),
        over(plate_rest.green, veil.green),
        over(plate_rest.blue, veil.blue),
    )
    .to_color();
    palette.plate_pressed = hsl.shifted_lightness(pressed_step).to_rgb8().to_color();
    palette.hover_veil = veil.to_color();
}

/// The secondary, tertiary and disabled text and the meter fill, each the
/// shade of the primary text's hue nearest the ground that reaches its
/// contrast on raised: from black up to the primary on dark, from white down
/// to it on light.
fn derive_text_tokens(palette: &mut Palette, ground: Ground) {
    let raised = Rgb8::from_color(palette.surface_raised);
    let text = Rgb8::from_color(palette.text_primary).to_hsl();
    let range = match ground {
        Ground::Dark => (0.0, text.lightness),
        Ground::Light => (text.lightness, 1.0),
    };
    let reaching = |contrast: f32| reaching_on(ground, text, raised, contrast, range);
    palette.text_secondary = reaching(SECONDARY_CONTRAST);
    palette.text_tertiary = reaching(TERTIARY_CONTRAST);
    palette.text_disabled = reaching(DISABLED_CONTRAST);
    palette.meter_fill = reaching(METER_FILL_CONTRAST);
}
