//! The tests of the light ground: the brand palette on Parchment, the nine
//! checks on every light family, the derived text tiers, the light accent,
//! the seed ranges and ramp, the recessed plates, the guards per ground, and
//! the dim text on every surface of either ground.

use super::color_math::{Hsl, contrast_ratio};
use super::guards::{check_theme, verdicts_both};
use super::surfaces::{
    LIGHTNESS_STEPS, SURFACE_LIGHTNESS_LIGHT, TEXT_LIGHTNESS_LIGHT, clamp_surface_seed,
    clamp_text_seed, surfaces_under_text,
};
use super::{
    AccentChoice, AccentPreset, AccentRefusalKind, Ground, Palette, Rgb8, SurfaceChoice,
    SurfaceFamily, ThemeChoice, choice_verdict,
};
use crate::render::color::Color;

fn rgb(color: Color) -> Rgb8 {
    Rgb8::from_color(color)
}

fn lightness(color: Color) -> f32 {
    rgb(color).to_hsl().lightness
}

fn light(accent: AccentChoice, surfaces: SurfaceChoice) -> ThemeChoice {
    ThemeChoice { accent, ground: Ground::Light, surfaces, text: None }
}

fn on_family(family: SurfaceFamily, accent: AccentChoice) -> Palette {
    Palette::resolve(&light(accent, SurfaceChoice::Family(family))).0
}

const CORRIDOR: AccentChoice = AccentChoice::Preset(AccentPreset::Corridor);

#[test]
fn the_light_brand_palette_is_what_parchment_and_corridor_derive() {
    let choice = light(CORRIDOR, SurfaceChoice::Family(SurfaceFamily::Parchment));
    let (palette, refusals) = Palette::resolve(&choice);
    assert!(refusals.is_empty(), "{refusals:?}");
    assert_eq!(palette, Palette::CORRIDOR_LIGHT, "{palette:#?}");
    assert!(Palette::CORRIDOR_LIGHT.is_light());
    assert!(!Palette::CORRIDOR.is_light());
    assert_eq!(Ground::of(&Palette::CORRIDOR_LIGHT), Ground::Light);
    assert_eq!(Ground::of(&Palette::CORRIDOR), Ground::Dark);
}

#[test]
fn every_light_family_with_every_preset_passes_all_nine_checks() {
    for family in SurfaceFamily::LIGHT {
        for preset in AccentPreset::ALL {
            let (palette, refusals) =
                Palette::resolve(&light(AccentChoice::Preset(preset), SurfaceChoice::Family(family)));
            assert!(refusals.is_empty(), "{family:?} {preset:?}: {refusals:?}");
            assert!(palette.is_light(), "{family:?}");
            let checks = check_theme(&palette).checks;
            assert_eq!(checks.len(), 9);
            for check in checks {
                assert!(check.passes, "{family:?} {preset:?}: {check:?}");
            }
        }
    }
}

#[test]
fn the_light_text_tiers_reach_their_contrast_and_are_the_lightest_that_do() {
    let mut palettes: Vec<Palette> =
        SurfaceFamily::LIGHT.into_iter().map(|family| on_family(family, CORRIDOR)).collect();
    let mut warm_text = light(CORRIDOR, SurfaceChoice::Seed(Rgb8::new(0xF0, 0xE8, 0xD8)));
    warm_text.text = Some(Rgb8::new(0x30, 0x24, 0x18));
    palettes.push(Palette::resolve(&warm_text).0);
    for (index, palette) in palettes.into_iter().enumerate() {
        let raised = rgb(palette.surface_raised);
        let text = rgb(palette.text_primary).to_hsl();
        let at_step = |step: u32| {
            let span = 1.0 - text.lightness;
            Hsl { lightness: 1.0 - span * step as f32 / LIGHTNESS_STEPS as f32, ..text }.to_rgb8()
        };
        let pressed = rgb(palette.surface_pressed);
        for (tier, contrast, surface) in [
            // A seed's ramp steps further, so its secondary text is held there.
            if index == SurfaceFamily::LIGHT.len() { (palette.text_secondary, 6.0, pressed) } else { (palette.text_secondary, 7.0, raised) },
            (palette.text_tertiary, 4.5, pressed),
            (palette.text_disabled, 2.5, raised),
            (palette.meter_fill, 3.7, raised),
        ] {
            let tier = rgb(tier);
            assert!(contrast_ratio(tier, surface) >= contrast, "{tier:?} at {contrast}");
            assert!(tier.to_hsl().lightness > text.lightness, "{tier:?} runs past the primary");
            let step = (0..=LIGHTNESS_STEPS).find(|step| at_step(*step) == tier).expect("a searched step");
            assert!(step > 0, "{tier:?}");
            assert!(contrast_ratio(at_step(step - 1), surface) < contrast, "{tier:?} at {contrast}");
        }
    }
}

#[test]
fn the_light_accent_is_corridor_s_exact_value_or_the_lightest_readable_shade() {
    let exact = Rgb8::new(0xB0, 0x54, 0x0A);
    for family in SurfaceFamily::LIGHT {
        let palette = on_family(family, CORRIDOR);
        assert_eq!(rgb(palette.accent), exact, "{family:?}");
        assert_eq!(rgb(palette.accent_hover), exact.to_hsl().shifted_lightness(-0.05).to_rgb8());
        assert_eq!(rgb(palette.accent_pressed), exact.to_hsl().shifted_lightness(-0.10).to_rgb8());
    }
    let ion = on_family(SurfaceFamily::Parchment, AccentChoice::Preset(AccentPreset::Ion));
    assert_eq!(rgb(ion.accent), Rgb8::new(0x1B, 0x7B, 0x89));
    // Already readable on light: kept exactly.
    let deep = Rgb8::new(0x1A, 0x4F, 0x8C);
    let raised = rgb(Palette::CORRIDOR_LIGHT.surface_raised);
    assert!(contrast_ratio(deep, raised) >= 4.5);
    let kept = on_family(SurfaceFamily::Parchment, AccentChoice::Custom(deep));
    assert_eq!(rgb(kept.accent), deep);
    // A deepened shade is never lighter than the seed, and reads.
    let presets = AccentPreset::ALL.into_iter().map(AccentChoice::Preset);
    let hues = (0..36).map(|step| {
        AccentChoice::Custom(Hsl { hue: step as f32 * 10.0, saturation: 0.7, lightness: 0.6 }.to_rgb8())
    });
    for accent in presets.chain(hues) {
        for family in SurfaceFamily::LIGHT {
            let palette = Palette::resolve(&light(accent, SurfaceChoice::Family(family))).0;
            let seed = match accent {
                AccentChoice::Preset(preset) => rgb(preset.swatch()),
                AccentChoice::Custom(colour) => colour,
            };
            if palette.accent == CORRIDOR_LIGHT_ACCENT || rgb(palette.accent) == seed {
                continue;
            }
            let drawn = rgb(palette.accent);
            assert!(drawn.to_hsl().lightness <= seed.to_hsl().lightness + 0.002, "{accent:?} {drawn:?}");
            assert!(contrast_ratio(drawn, rgb(palette.surface_raised)) >= 4.5, "{accent:?}");
        }
    }
}

const CORRIDOR_LIGHT_ACCENT: Color = Palette::CORRIDOR_LIGHT.accent;

#[test]
fn a_light_seed_is_clamped_into_the_light_ranges() {
    let black = clamp_surface_seed(Rgb8::new(0, 0, 0), Ground::Light).to_hsl();
    assert!(black.lightness >= SURFACE_LIGHTNESS_LIGHT.0 - 0.005, "{black:?}");
    let orange = clamp_surface_seed(Rgb8::new(0xFF, 0x80, 0x00), Ground::Light).to_hsl();
    let room = 1.0 - (2.0 * orange.lightness - 1.0).abs();
    assert!(orange.saturation * room <= 0.12 + 0.01, "{orange:?}");
    let white = clamp_text_seed(Rgb8::new(0xFF, 0xFF, 0xFF), Ground::Light).to_hsl();
    assert!(white.lightness <= TEXT_LIGHTNESS_LIGHT.1 + 0.005, "{white:?}");
    let parchment = rgb(Palette::CORRIDOR_LIGHT.surface_base);
    assert_eq!(clamp_surface_seed(parchment, Ground::Light), parchment);
    let text = rgb(Palette::CORRIDOR_LIGHT.text_primary);
    assert_eq!(clamp_text_seed(text, Ground::Light), text);
}

#[test]
fn a_light_family_s_base_as_a_seed_lands_near_its_table() {
    let roles = |palette: &Palette| {
        [
            palette.surface_base,
            palette.surface_raised,
            palette.surface_control,
            palette.surface_pressed,
        ]
    };
    for family in SurfaceFamily::LIGHT {
        let table = on_family(family, CORRIDOR);
        let seed = rgb(table.surface_base);
        let seeded = Palette::resolve(&light(CORRIDOR, SurfaceChoice::Seed(seed))).0;
        // Every surface of the default family; the base and raised of the others.
        let checked = if family == SurfaceFamily::Parchment { 4 } else { 2 };
        for (index, (made, wanted)) in roles(&seeded).into_iter().zip(roles(&table)).enumerate().take(checked) {
            let apart = (lightness(made) - lightness(wanted)).abs();
            assert!(apart <= 0.01, "{family:?} role {index}: {apart}");
        }
        // A seed's lines are softer than the table's, and about as easy to see:
        // the steps leave its strong line a little lighter.
        for (made, wanted) in [(seeded.stroke_subtle, table.stroke_subtle), (seeded.stroke_strong, table.stroke_strong)] {
            let apart = contrast_ratio(rgb(made), seed) - contrast_ratio(rgb(wanted), seed);
            assert!(family != SurfaceFamily::Parchment || apart.abs() <= 0.15, "{made:?}: {apart}");
        }
    }
}

#[test]
fn plates_recess_into_a_light_ground_and_the_hover_sits_between() {
    let mut palettes: Vec<Palette> =
        SurfaceFamily::LIGHT.into_iter().map(|family| on_family(family, CORRIDOR)).collect();
    for seed in [Rgb8::new(0xFF, 0xFF, 0xFF), Rgb8::new(0xE0, 0xE8, 0xF8), Rgb8::new(0, 0, 0)] {
        palettes.push(Palette::resolve(&light(CORRIDOR, SurfaceChoice::Seed(seed))).0);
    }
    for palette in palettes {
        let base = lightness(palette.surface_base);
        let rest = lightness(palette.plate_rest);
        // A white seed leaves raised no room above it: raised stops at white.
        let raised = lightness(palette.surface_raised);
        assert!(rest < base && (base < raised || raised >= 1.0), "{palette:?}");
        assert!(lightness(palette.plate_pressed) < lightness(palette.plate_hover), "{palette:?}");
        assert!(lightness(palette.plate_hover) < rest, "{palette:?}");
    }
    let parchment = Palette::CORRIDOR_LIGHT;
    let track = rgb(parchment.surface_control).to_hsl().shifted_lightness(-0.01).to_rgb8();
    assert_eq!(rgb(parchment.meter_track), track);
}

#[test]
fn the_light_ground_has_its_own_shadows_lip_and_a_light_scrim() {
    let palette = Palette::CORRIDOR_LIGHT;
    assert_eq!(palette.shadow_key, Color::from_rgb8(0, 0, 0).with_alpha(0.16));
    assert_eq!(palette.shadow_ambient, Color::from_rgb8(0, 0, 0).with_alpha(0.10));
    assert_eq!(palette.glass_lip, Color::from_rgb8(0xFF, 0xFF, 0xFF).with_alpha(0.5));
    for ground in Ground::ALL {
        for family in [SurfaceFamily::default_on(ground), SurfaceFamily::Void, SurfaceFamily::Daylight] {
            if family.ground() != ground {
                continue;
            }
            let choice = ThemeChoice { accent: CORRIDOR, ground, surfaces: SurfaceChoice::Family(family), text: None };
            let palette = Palette::resolve(&choice).0;
            assert_eq!(palette.scrim, palette.surface_base.with_alpha(0.72), "{family:?}");
            assert_eq!(palette.is_light(), ground == Ground::Light, "{family:?}");
        }
    }
}

#[test]
fn an_accent_is_judged_on_the_ground_in_effect() {
    let both = |accent: Rgb8| {
        let dark = ThemeChoice::with_accent(AccentChoice::Custom(accent));
        let light = light(AccentChoice::Custom(accent), SurfaceChoice::Family(SurfaceFamily::Parchment));
        verdicts_both(&dark, &light)
    };
    let crimson = both(Rgb8::new(0xD8, 0x1E, 0x4E));
    // Far enough from the alert on both grounds; on Warm it reads at only
    // about 3.6:1, so dark refuses it for contrast, never for its hue.
    let crimson = crimson.map(|(ground, _, _, verdict)| (ground, verdict));
    assert_eq!(crimson, [(Ground::Dark, Err(AccentRefusalKind::TooFaint)), (Ground::Light, Ok(()))]);
    let red = both(Rgb8::new(0xE0, 0x53, 0x3B));
    for (ground, _, _, verdict) in red {
        assert_eq!(verdict, Err(AccentRefusalKind::TooCloseToAlert), "{ground:?}");
    }
    let grey = both(Rgb8::new(0x20, 0x20, 0x20));
    assert_eq!(grey[0].3, Err(AccentRefusalKind::TooFaint));
    assert_eq!(grey[1].3, Ok(()));
    assert_eq!(grey[1].1, Rgb8::new(0x20, 0x20, 0x20), "readable on light, kept");
    let corridor = verdicts_both(
        &ThemeChoice::with_accent(CORRIDOR),
        &light(CORRIDOR, SurfaceChoice::Family(SurfaceFamily::Parchment)),
    );
    assert_eq!(corridor[0].1, Rgb8::new(0xF2, 0x8C, 0x28));
    assert_eq!(corridor[1].1, Rgb8::new(0xB0, 0x54, 0x0A));
    assert!(corridor[1].2 >= 4.5, "{corridor:?}");
    let light_grey = light(AccentChoice::Custom(Rgb8::new(0x20, 0x20, 0x20)), SurfaceChoice::Family(SurfaceFamily::Fog));
    assert_eq!(choice_verdict(&light_grey), Ok(()));
}

#[test]
fn dim_text_reads_on_every_surface_of_any_family_and_any_seed() {
    let seeds = (0..24).flat_map(|hue| {
        [(0.0, 0.0), (0.05, 0.9), (0.12, 1.0), (0.88, 1.0), (0.93, 0.6), (1.0, 0.0)].map(|(lightness, saturation)| {
            SurfaceChoice::Seed(Hsl { hue: hue as f32 * 15.0, saturation, lightness }.to_rgb8())
        })
    });
    let families = |ground: Ground| {
        let all = SurfaceFamily::LIGHT.into_iter().chain([SurfaceFamily::Warm, SurfaceFamily::Graphite, SurfaceFamily::Void]);
        all.filter(move |family| family.ground() == ground).map(SurfaceChoice::Family)
    };
    for ground in Ground::ALL {
        for surfaces in seeds.clone().chain(families(ground)) {
            for text in [None, Some(Rgb8::new(0x30, 0x24, 0x18)), Some(Rgb8::new(0xE0, 0xE4, 0xE8)), Some(Rgb8::new(0x80, 0x20, 0x20))] {
                let palette = Palette::resolve(&ThemeChoice { accent: CORRIDOR, ground, surfaces, text }).0;
                let name = format!("{ground:?} {surfaces:?} {text:?}");
                let on = |ink: Color, surface: Rgb8| contrast_ratio(rgb(ink), surface);
                for surface in surfaces_under_text(&palette) {
                    assert!(on(palette.text_tertiary, surface) >= 4.5, "{name}: {surface:?}");
                    assert!(on(palette.text_secondary, surface) > on(palette.text_tertiary, surface), "{name}: the tiers keep their order");
                }
            }
        }
    }
}
