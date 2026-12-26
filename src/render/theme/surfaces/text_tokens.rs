//! The text tokens under the primary text. Each takes the lightness nearest
//! the ground that still reaches its contrast on the raised surface, and the
//! dim text on the surface it is hardest to read on, a pressed one.

// -- Crate Imports --
use super::super::color_math::{Rgb8, contrast_ratio};
use super::super::ground::Ground;
use super::super::palette::Palette;
use super::reach::reaching_on;
use crate::render::color::Color;

/// The contrasts reached on the raised surface.
const SECONDARY_CONTRAST: f32 = 7.0;
const DISABLED_CONTRAST: f32 = 2.5;
const METER_FILL_CONTRAST: f32 = 3.7;
/// The dim text's, on every surface.
const TERTIARY_CONTRAST: f32 = 4.5;
/// The secondary text's on every surface of a seed's ramp, whose steps would
/// otherwise bring it down to the dim text.
const SECONDARY_ON_SEED_CONTRAST: f32 = 6.0;
/// The dim text kept by hand on the dark families, brighter where a family's
/// surfaces need it.
const KEPT_DIM: Rgb8 = Rgb8::new(0x8B, 0x89, 0x85);

/// The tokens from the primary text's own hue: from black up to it on dark,
/// from white down to it on light. `seeded` says the surfaces are a seed's.
pub(super) fn derive_text_tokens(palette: &mut Palette, ground: Ground, seeded: bool) {
    let raised = Rgb8::from_color(palette.surface_raised);
    let hardest = hardest_surface(palette);
    let text = Rgb8::from_color(palette.text_primary).to_hsl();
    let range = match ground {
        Ground::Dark => (0.0, text.lightness),
        Ground::Light => (text.lightness, 1.0),
    };
    let reaching = |contrast: f32, surface: Rgb8| reaching_on(ground, text, surface, contrast, range);
    palette.text_secondary = reaching(SECONDARY_CONTRAST, raised);
    if seeded && contrast_ratio(Rgb8::from_color(palette.text_secondary), hardest) < SECONDARY_ON_SEED_CONTRAST {
        palette.text_secondary = reaching(SECONDARY_ON_SEED_CONTRAST, hardest);
    }
    palette.text_tertiary = reaching(TERTIARY_CONTRAST, hardest);
    palette.text_disabled = reaching(DISABLED_CONTRAST, raised);
    palette.meter_fill = reaching(METER_FILL_CONTRAST, raised);
}

/// The dim text on a dark family: the kept one, or the darkest shade above it
/// that reads on every surface of the family.
pub(super) fn kept_dim(palette: &Palette) -> Color {
    let hardest = hardest_surface(palette);
    if contrast_ratio(KEPT_DIM, hardest) >= TERTIARY_CONTRAST {
        return KEPT_DIM.to_color();
    }
    let kept = KEPT_DIM.to_hsl();
    reaching_on(Ground::Dark, kept, hardest, TERTIARY_CONTRAST, (kept.lightness, 1.0))
}

/// The surfaces text lies on.
pub(in crate::render::theme) fn surfaces_under_text(palette: &Palette) -> [Rgb8; 7] {
    [
        palette.surface_base,
        palette.surface_raised,
        palette.surface_control,
        palette.surface_pressed,
        palette.plate_rest,
        palette.plate_hover,
        palette.plate_pressed,
    ]
    .map(Rgb8::from_color)
}

/// Of the surfaces under text, the one the primary text reads the least on.
fn hardest_surface(palette: &Palette) -> Rgb8 {
    let text = Rgb8::from_color(palette.text_primary);
    let reads = |surface: &Rgb8| contrast_ratio(text, *surface);
    let surfaces = surfaces_under_text(palette);
    surfaces.into_iter().min_by(|one, other| reads(one).total_cmp(&reads(other))).unwrap_or(text)
}
