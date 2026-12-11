//! The hide tint: the primary text at the mockup's alpha on each ground,
//! following the text and the ground of every FAMILIES.into_iter().filter(|family| family.ground() == ground), and legible under the
//! text and glyph a hide chip draws on it.

use super::color_math::{Rgb8, contrast_ratio};
use super::derive::preset_palette;
use super::{AccentChoice, AccentPreset, Ground, Palette, SurfaceChoice, SurfaceFamily, ThemeChoice};
use crate::render::color::Color;

/// Every family.
const FAMILIES: [SurfaceFamily; 6] = [
    SurfaceFamily::Warm,
    SurfaceFamily::Graphite,
    SurfaceFamily::Void,
    SurfaceFamily::Parchment,
    SurfaceFamily::Fog,
    SurfaceFamily::Daylight,
];

/// The lowest contrast of the primary text over the tint on the bar.
const MINIMUM_ON_TINT: f32 = 4.5;

fn rgb(color: Color) -> Rgb8 {
    Rgb8::from_color(color)
}

/// `top` laid over opaque `under`, per channel.
fn over(top: Color, under: Color) -> Rgb8 {
    let (t, u) = (rgb(top), rgb(under));
    let blend = |t: u8, u: u8| (f32::from(t) * top.alpha + f32::from(u) * (1.0 - top.alpha)).round() as u8;
    Rgb8::new(blend(t.red, u.red), blend(t.green, u.green), blend(t.blue, u.blue))
}

#[test]
fn the_tint_is_the_primary_text_at_the_mockups_alpha_on_each_ground() {
    assert_eq!(Palette::CORRIDOR.hide_tint, Palette::CORRIDOR.text_primary.with_alpha(0.20));
    assert_eq!(Palette::CORRIDOR_LIGHT.hide_tint, Palette::CORRIDOR_LIGHT.text_primary.with_alpha(0.18));
    for preset in AccentPreset::ALL {
        let palette = preset_palette(preset);
        assert_eq!(palette.hide_tint, palette.text_primary.with_alpha(0.20), "{preset:?}");
    }
}

#[test]
fn the_tint_follows_the_ground_and_a_chosen_text() {
    let corridor = AccentChoice::Preset(AccentPreset::Corridor);
    for ground in Ground::ALL {
        for family in FAMILIES.into_iter().filter(|family| family.ground() == ground) {
            let choice = ThemeChoice { accent: corridor, ground, surfaces: SurfaceChoice::Family(family), text: Some(Rgb8::new(0x80, 0xA0, 0xC0)) };
            let palette = Palette::resolve(&choice).0;
            let alpha = if ground == Ground::Light { 0.18 } else { 0.20 };
            assert_eq!(palette.hide_tint, palette.text_primary.with_alpha(alpha), "{family:?}");
        }
    }
}

#[test]
fn the_primary_text_reads_over_the_tint_on_the_bar_in_light_and_dark() {
    let corridor = AccentChoice::Preset(AccentPreset::Corridor);
    for ground in Ground::ALL {
        for family in FAMILIES.into_iter().filter(|family| family.ground() == ground) {
            let choice = ThemeChoice { accent: corridor, ground, surfaces: SurfaceChoice::Family(family), text: None };
            let palette = Palette::resolve(&choice).0;
            let plate = over(palette.hide_tint, palette.surface_pressed);
            let ratio = contrast_ratio(rgb(palette.text_primary), plate);
            assert!(ratio >= MINIMUM_ON_TINT, "{family:?}: {ratio}");
        }
    }
}
