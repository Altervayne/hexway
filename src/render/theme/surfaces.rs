//! The surfaces and the text a palette is drawn on: three exact families, or
//! a surface seed and a text seed, each clamped into the range that keeps
//! every rule readable. A seed derives its ramp by fixed lightness steps,
//! keeping its hue and saturation; the text tokens under the primary text
//! take the lowest lightness that still reaches their contrast on the raised
//! surface. Clamping happens here, at use: the value a file holds is never
//! changed.

// -- Crate Imports --
use super::color_math::{Hsl, Rgb8, contrast_ratio, hue_distance_degrees};
use super::guards::GREY_SATURATION;
use super::palette::{HOVER_VEIL_ON_PLATE, HOVER_VEIL_ON_SURFACE, Palette};
use crate::render::color::Color;

/// The darkest and lightest a surface seed may be, and how colourful.
pub const SURFACE_LIGHTNESS: (f32, f32) = (0.0, 0.12);
pub const SURFACE_CHROMA: f32 = 0.12;
/// The range a text seed is held in.
pub const TEXT_LIGHTNESS: (f32, f32) = (0.86, 0.94);
pub const TEXT_CHROMA: f32 = 0.06;

/// The contrasts on the raised surface the derived text tokens reach.
const SECONDARY_CONTRAST: f32 = 7.0;
const TERTIARY_CONTRAST: f32 = 4.5;
const DISABLED_CONTRAST: f32 = 2.5;
const METER_FILL_CONTRAST: f32 = 3.7;
const CRITICAL_CONTRAST: f32 = 4.5;
/// How finely a token's lightness is searched.
const LIGHTNESS_STEPS: u32 = 200;
/// The alert's hue and saturation, whatever the surfaces.
const CRITICAL_HUE: f32 = 9.0;
const CRITICAL_SATURATION: f32 = 0.72;
/// The paused call's hue and saturation, the hue it moves to beside a blue
/// accent, how near the accent's hue the blue may sit before it moves, and
/// its contrast on the raised surface.
const PAUSED_HUE: f32 = 212.0;
const PAUSED_AWAY_HUE: f32 = 272.0;
const PAUSED_SATURATION: f32 = 0.45;
pub(super) const PAUSED_ACCENT_DISTANCE: f32 = 40.0;
pub(super) const PAUSED_CONTRAST: f32 = 4.5;

/// A curated set of surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceFamily {
    Warm,
    Graphite,
    Void,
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

/// The surface seed actually used for `seed`.
pub fn clamp_surface_seed(seed: Rgb8) -> Rgb8 {
    clamped(seed, SURFACE_LIGHTNESS, SURFACE_CHROMA)
}

/// The text seed actually used for `seed`.
pub fn clamp_text_seed(seed: Rgb8) -> Rgb8 {
    clamped(seed, TEXT_LIGHTNESS, TEXT_CHROMA)
}

/// `base` with its surfaces and text taken from `surfaces` and `text`.
pub(super) fn with_surfaces(base: Palette, surfaces: SurfaceChoice, text: Option<Rgb8>) -> Palette {
    let mut palette = match surfaces {
        SurfaceChoice::Family(SurfaceFamily::Warm) => base,
        SurfaceChoice::Family(SurfaceFamily::Graphite) => family(base, GRAPHITE),
        SurfaceChoice::Family(SurfaceFamily::Void) => family(base, VOID),
        SurfaceChoice::Seed(seed) => seeded(base, clamp_surface_seed(seed)),
    };
    let derive_text = text.is_some() || matches!(surfaces, SurfaceChoice::Seed(_));
    if let Some(seed) = text {
        palette.text_primary = clamp_text_seed(seed).to_color();
    }
    if derive_text {
        derive_text_tokens(&mut palette);
    }
    if surfaces != SurfaceChoice::Family(SurfaceFamily::Warm) {
        palette.status_critical = critical_on(Rgb8::from_color(palette.surface_raised));
    }
    palette.texture_dot = palette.text_primary.with_alpha(base.texture_dot.alpha);
    palette
}

/// A family's six exact surfaces: base, raised, control, pressed, and the
/// subtle and strong strokes.
type FamilyTable = [Rgb8; 6];

const GRAPHITE: FamilyTable = [
    Rgb8::new(0x10, 0x12, 0x16),
    Rgb8::new(0x16, 0x1A, 0x1F),
    Rgb8::new(0x1F, 0x24, 0x2B),
    Rgb8::new(0x29, 0x30, 0x3A),
    Rgb8::new(0x32, 0x3A, 0x44),
    Rgb8::new(0x4A, 0x55, 0x62),
];
const VOID: FamilyTable = [
    Rgb8::new(0x00, 0x00, 0x00),
    Rgb8::new(0x0C, 0x0B, 0x0A),
    Rgb8::new(0x1A, 0x18, 0x15),
    Rgb8::new(0x24, 0x21, 0x1D),
    Rgb8::new(0x2E, 0x2A, 0x25),
    Rgb8::new(0x48, 0x42, 0x3A),
];

/// The palette on a family's exact surfaces; the island gradient sits 1.2
/// lightness points either side of raised and the meter track one above
/// control.
fn family(base: Palette, table: FamilyTable) -> Palette {
    let [surface, raised, control, pressed, subtle, strong] = table;
    let step = |color: Rgb8, by: f32| color.to_hsl().shifted_lightness(by).to_rgb8();
    let mut palette = Palette {
        surface_base: surface.to_color(),
        surface_raised: raised.to_color(),
        surface_control: control.to_color(),
        surface_pressed: pressed.to_color(),
        raised_top: step(raised, 0.012).to_color(),
        raised_bottom: step(raised, -0.012).to_color(),
        meter_track: step(control, 0.01).to_color(),
        stroke_subtle: subtle.to_color(),
        stroke_strong: strong.to_color(),
        ..base
    };
    plates(&mut palette, surface);
    palette
}

/// The palette on surfaces derived from `seed`, already clamped.
fn seeded(base: Palette, seed: Rgb8) -> Palette {
    let hsl = seed.to_hsl();
    let at = |by: f32| hsl.shifted_lightness(by).to_rgb8().to_color();
    let mut palette = Palette {
        surface_base: seed.to_color(),
        surface_raised: at(0.025),
        surface_control: at(0.06),
        surface_pressed: at(0.09),
        raised_top: at(0.037),
        raised_bottom: at(0.013),
        meter_track: at(0.07),
        stroke_subtle: at(0.12),
        stroke_strong: at(0.20),
        ..base
    };
    plates(&mut palette, seed);
    palette
}

/// Start's plates and the hover veil, from the base: the veil is set so it
/// lands on the control colour over the base, and the hovered plate is what
/// it makes over a resting one.
fn plates(palette: &mut Palette, surface: Rgb8) {
    let hsl = surface.to_hsl();
    let plate_rest = hsl.shifted_lightness(0.04).to_rgb8();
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
    palette.plate_pressed = hsl.shifted_lightness(0.10).to_rgb8().to_color();
    palette.hover_veil = veil.to_color();
}

/// The secondary, tertiary and disabled text and the meter fill, each the
/// darkest of the primary text's hue that reaches its contrast on raised.
fn derive_text_tokens(palette: &mut Palette) {
    let raised = Rgb8::from_color(palette.surface_raised);
    let text = Rgb8::from_color(palette.text_primary).to_hsl();
    let reaching = |contrast: f32| lowest_reaching(text, raised, contrast, (0.0, text.lightness));
    palette.text_secondary = reaching(SECONDARY_CONTRAST);
    palette.text_tertiary = reaching(TERTIARY_CONTRAST);
    palette.text_disabled = reaching(DISABLED_CONTRAST);
    palette.meter_fill = reaching(METER_FILL_CONTRAST);
}

/// The alert colour for `raised`: its hue and saturation, at the darkest
/// lightness from 0.30 to 0.80 that reaches its contrast.
fn critical_on(raised: Rgb8) -> Color {
    let alert = Hsl {
        hue: CRITICAL_HUE,
        saturation: CRITICAL_SATURATION,
        lightness: 0.5,
    };
    lowest_reaching(alert, raised, CRITICAL_CONTRAST, (0.30, 0.80))
}

/// The paused call's hue beside `accent`: the blue, or the lavender when the
/// accent's hue sits nearer the blue than the distance allows and the
/// lavender is farther from it. A grey accent never moves it.
pub(super) fn paused_hue(accent: Hsl) -> f32 {
    let from = |hue: f32| hue_distance_degrees(accent.hue, hue);
    let near = accent.saturation >= GREY_SATURATION && from(PAUSED_HUE) < PAUSED_ACCENT_DISTANCE;
    if near && from(PAUSED_AWAY_HUE) > from(PAUSED_HUE) { PAUSED_AWAY_HUE } else { PAUSED_HUE }
}

/// The paused call's colour on `raised` beside `accent`: its hue at the
/// darkest lightness from 0.30 to 0.80 that reaches its contrast.
pub(super) fn paused_on(raised: Rgb8, accent: Hsl) -> Color {
    let paused = Hsl {
        hue: paused_hue(accent),
        saturation: PAUSED_SATURATION,
        lightness: 0.5,
    };
    lowest_reaching(paused, raised, PAUSED_CONTRAST, (0.30, 0.80))
}

/// `colour` at the lowest lightness in `range` whose contrast on `surface`
/// reaches `contrast`, searched in even steps; the range's top when none
/// does.
fn lowest_reaching(colour: Hsl, surface: Rgb8, contrast: f32, (low, high): (f32, f32)) -> Color {
    (0..=LIGHTNESS_STEPS)
        .map(|step| low + (high - low) * step as f32 / LIGHTNESS_STEPS as f32)
        .map(|lightness| Hsl { lightness, ..colour }.to_rgb8())
        .find(|candidate| contrast_ratio(*candidate, surface) >= contrast)
        .unwrap_or_else(|| Hsl { lightness: high, ..colour }.to_rgb8())
        .to_color()
}
