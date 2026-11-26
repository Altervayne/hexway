//! The tests of the logo's inks: Corridor's brand table on dark, the steps
//! from any other accent, and the floor, the bar's separation and the darker
//! petals on every light family.

use super::color_math::{Hsl, contrast_ratio};
use super::logo_inks::LogoInks;
use super::{
    AccentChoice, AccentPreset, Ground, Palette, Rgb8, SurfaceChoice, SurfaceFamily, ThemeChoice,
};
use crate::render::color::Color;

fn rgb(color: Color) -> Rgb8 {
    Rgb8::from_color(color)
}

fn lightness(color: Color) -> f32 {
    rgb(color).to_hsl().lightness
}

fn accents() -> Vec<AccentChoice> {
    let crimson = AccentChoice::Custom(Rgb8::new(0xD8, 0x1E, 0x4E));
    let pale = AccentChoice::Custom(Rgb8::new(0xF0, 0xF0, 0xE0));
    AccentPreset::ALL.into_iter().map(AccentChoice::Preset).chain([crimson, pale]).collect()
}

#[test]
fn corridor_on_dark_is_the_brand_table_exactly() {
    let brand = LogoInks {
        brackets: Color::from_rgb8(0xDD, 0x6B, 0x0D),
        bar: Color::from_rgb8(0xAC, 0x5C, 0x1A),
        motif: Color::from_rgb8(0xF2, 0x8C, 0x28),
        petal_near: Color::from_rgb8(0xF5, 0xA6, 0x5A),
        petal_far: Color::from_rgb8(0xF8, 0xC4, 0x8C),
    };
    assert_eq!(LogoInks::CORRIDOR, brand);
    assert_eq!(Palette::CORRIDOR.logo, brand);
    for family in [SurfaceFamily::Warm, SurfaceFamily::Graphite, SurfaceFamily::Void] {
        let choice = ThemeChoice {
            surfaces: SurfaceChoice::Family(family),
            ..ThemeChoice::with_accent(AccentChoice::Preset(AccentPreset::Corridor))
        };
        assert_eq!(Palette::resolve(&choice).0.logo, brand, "{family:?}");
    }
}

#[test]
fn any_other_accent_on_dark_takes_the_measured_steps() {
    let verdant = Rgb8::new(0x4C, 0xC3, 0x8A);
    let raised = rgb(Palette::CORRIDOR.surface_raised);
    let inks = LogoInks::derive(verdant, false, Ground::Dark, raised);
    let hsl = verdant.to_hsl();
    assert_eq!(rgb(inks.motif), verdant);
    assert_eq!(rgb(inks.brackets), hsl.shifted_lightness(-0.094).to_rgb8());
    let bar = Hsl { saturation: hsl.saturation * 0.83, ..hsl }.shifted_lightness(-0.165).to_rgb8();
    assert_eq!(rgb(inks.bar), bar);
    assert_eq!(rgb(inks.petal_near), hsl.shifted_lightness(0.10).to_rgb8());
    assert_eq!(rgb(inks.petal_far), hsl.shifted_lightness(0.21).to_rgb8());
    let palette = Palette::resolve(&ThemeChoice::with_accent(AccentChoice::Preset(AccentPreset::Verdant))).0;
    assert_eq!(palette.logo, inks);
}

#[test]
fn on_light_every_ink_reads_the_bar_sits_below_and_the_petals_step_darker() {
    for family in [SurfaceFamily::Parchment, SurfaceFamily::Fog, SurfaceFamily::Daylight] {
        for accent in accents() {
            let choice = ThemeChoice {
                accent,
                ground: Ground::Light,
                surfaces: SurfaceChoice::Family(family),
                text: None,
            };
            let palette = Palette::resolve(&choice).0;
            let raised = rgb(palette.surface_raised);
            let inks = palette.logo;
            let what = format!("{family:?} {accent:?} {inks:?}");
            for ink in [inks.brackets, inks.bar, inks.motif, inks.petal_near, inks.petal_far] {
                assert!(contrast_ratio(rgb(ink), raised) >= 3.0, "{what}");
            }
            // One 8-bit step of rounding either way.
            assert!(lightness(inks.brackets) - lightness(inks.bar) >= 0.06 - 0.004, "{what}");
            assert!(lightness(inks.petal_near) < lightness(inks.motif), "{what}");
            assert!(lightness(inks.petal_far) < lightness(inks.petal_near), "{what}");
        }
    }
}

#[test]
fn the_inks_follow_the_accent_as_chosen_not_as_deepened() {
    let ion = Rgb8::new(0x3C, 0xC4, 0xD8);
    let choice = ThemeChoice {
        accent: AccentChoice::Preset(AccentPreset::Ion),
        ground: Ground::Light,
        surfaces: SurfaceChoice::Family(SurfaceFamily::Parchment),
        text: None,
    };
    let palette = Palette::resolve(&choice).0;
    let raised = rgb(palette.surface_raised);
    assert_eq!(palette.logo, LogoInks::derive(ion, false, Ground::Light, raised));
    assert_ne!(palette.logo, LogoInks::derive(rgb(palette.accent), false, Ground::Light, raised));
    let corridor = Palette::CORRIDOR_LIGHT.logo;
    assert_eq!(rgb(corridor.brackets), Rgb8::new(0xDD, 0x6B, 0x0D), "already reads on Parchment");
}
