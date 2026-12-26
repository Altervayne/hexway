//! The tests of the theme: the reference contrasts of the Corridor palette, the
//! curated accents, the custom derivation, and the guards.

use super::color_math::{contrast_ratio, hue_distance_degrees};
use super::derive::preset_palette;
use super::guards::{CheckKind, check_theme};
use super::{
    AccentChoice, AccentPreset, AccentRefusalKind, Ground, Palette, Rgb8, ThemeChoice,
    accent_verdict,
};

fn rgb(color: crate::render::color::Color) -> Rgb8 {
    Rgb8::from_color(color)
}

fn assert_near(measured: f32, expected: f32, what: &str) {
    assert!(
        (measured - expected).abs() < 0.06,
        "{what}: measured {measured:.3}, expected {expected}"
    );
}

#[test]
fn the_corridor_palette_holds_its_reference_contrasts() {
    let palette = Palette::CORRIDOR;
    let raised = rgb(palette.surface_raised);
    let on_raised = |color| contrast_ratio(rgb(color), raised);
    assert_near(on_raised(palette.text_primary), 14.3, "text_primary");
    assert_near(on_raised(palette.text_secondary), 8.0, "text_secondary");
    assert_near(on_raised(palette.text_tertiary), 5.8, "text_tertiary");
    assert_near(on_raised(palette.accent), 7.3, "accent");
    assert_near(on_raised(palette.meter_fill), 3.7, "meter_fill");
    assert_near(on_raised(palette.status_critical), 4.6, "status_critical");
    assert_near(
        contrast_ratio(rgb(palette.on_accent), rgb(palette.accent)),
        7.6,
        "on_accent",
    );
}

#[test]
fn every_rule_passes_on_the_corridor_palette() {
    for check in check_theme(&Palette::CORRIDOR).checks {
        assert!(check.passes, "{check:?}");
    }
}

#[test]
fn the_corridor_preset_derives_to_the_exact_brand_palette() {
    assert_eq!(preset_palette(AccentPreset::Corridor), Palette::CORRIDOR);
    let choice = ThemeChoice::with_accent(AccentChoice::Preset(AccentPreset::Corridor));
    assert_eq!(Palette::resolve(&choice), (Palette::CORRIDOR, Vec::new()));
}

#[test]
fn the_six_curated_accents_pass_on_warm() {
    for preset in AccentPreset::ALL {
        let palette = preset_palette(preset);
        for check in check_theme(&palette).checks {
            let is_refusing_rule = check.kind != CheckKind::ActiveLineVersusAccent;
            assert!(!is_refusing_rule || check.passes, "{preset:?}: {check:?}");
        }
        assert_eq!(accent_verdict(rgb(palette.accent)), Ok(()), "{preset:?}");
    }
}

#[test]
fn mono_moves_the_active_line_to_the_secondary_text() {
    let mono = preset_palette(AccentPreset::Mono);
    assert_eq!(mono.active_line, Palette::CORRIDOR.text_secondary);
    assert_eq!(
        preset_palette(AccentPreset::Ion).active_line,
        Palette::CORRIDOR.text_primary
    );
}

#[test]
fn the_active_line_check_measures_the_line_drawn_against_the_accent() {
    for preset in AccentPreset::ALL {
        let palette = preset_palette(preset);
        let checks = check_theme(&palette);
        let check = checks.check(CheckKind::ActiveLineVersusAccent).expect("measured");
        let apart = (rgb(palette.active_line).to_hsl().lightness - rgb(palette.accent).to_hsl().lightness).abs();
        assert!((check.measured - apart).abs() < 1e-6, "{preset:?}: {check:?}");
        assert_eq!(check.minimum, 0.20, "{preset:?}");
        assert_eq!(check.passes, apart >= 0.20, "{preset:?}");
    }
    let mono = check_theme(&preset_palette(AccentPreset::Mono));
    let moved = mono.check(CheckKind::ActiveLineVersusAccent).expect("measured");
    let ion = check_theme(&preset_palette(AccentPreset::Ion));
    assert!(ion.check(CheckKind::ActiveLineVersusAccent).expect("measured").passes);
    assert!(moved.measured < ion.check(CheckKind::ActiveLineVersusAccent).expect("measured").measured);
}

#[test]
fn a_red_accent_is_refused_as_too_close_to_the_alert_with_two_suggestions() {
    for red in [Rgb8::new(0xE0, 0x53, 0x3B), Rgb8::new(0xD9, 0x34, 0x2B)] {
        let (palette, refusals) =
            Palette::resolve(&ThemeChoice::with_accent(AccentChoice::Custom(red)));
        assert_eq!(palette, Palette::CORRIDOR);
        assert_eq!(refusals.len(), 1);
        assert_eq!(refusals[0].failed, CheckKind::AccentVersusAlert);
        assert_eq!(refusals[0].suggestions.len(), 2);
        for suggestion in &refusals[0].suggestions {
            let distance = hue_distance_degrees(suggestion.to_hsl().hue, red.to_hsl().hue);
            assert!(distance > 0.0, "{suggestion:?}");
        }
        assert_eq!(accent_verdict(red), Err(AccentRefusalKind::TooCloseToAlert));
    }
}

#[test]
fn a_dark_accent_is_refused_as_too_faint() {
    assert_eq!(
        accent_verdict(Rgb8::new(0x20, 0x20, 0x20)),
        Err(AccentRefusalKind::TooFaint)
    );
}

#[test]
fn a_custom_accent_derives_its_ramp_and_washes_deterministically() {
    let accent = Rgb8::new(0x3C, 0xC4, 0xD8);
    let choice = ThemeChoice::with_accent(AccentChoice::Custom(accent));
    let (palette, refusals) = Palette::resolve(&choice);
    assert!(refusals.is_empty());
    assert_eq!(Palette::resolve(&choice).0, palette);
    assert_eq!(rgb(palette.accent), accent);
    let lightness = |color| rgb(color).to_hsl().lightness;
    assert_near(
        lightness(palette.accent_hover) - accent.to_hsl().lightness,
        0.08,
        "hover",
    );
    assert_near(
        accent.to_hsl().lightness - lightness(palette.accent_pressed),
        0.15,
        "pressed",
    );
    assert_eq!(palette.accent_wash, palette.accent.with_alpha(0.14));
    assert_eq!(palette.accent_wash_strong, palette.accent.with_alpha(0.25));
    assert_eq!(palette.surface_raised, Palette::CORRIDOR.surface_raised);
}

#[test]
fn hsl_round_trips_and_hue_distance_wraps() {
    for color in [
        Rgb8::new(0xF2, 0x8C, 0x28),
        Rgb8::new(0x3C, 0xC4, 0xD8),
        Rgb8::new(0x9B, 0x7B, 0xF2),
        Rgb8::new(0x00, 0x00, 0x00),
        Rgb8::new(0xFF, 0xFF, 0xFF),
    ] {
        assert_eq!(color.to_hsl().to_rgb8(), color);
    }
    assert_eq!(hue_distance_degrees(350.0, 10.0), 20.0);
    assert_eq!(hue_distance_degrees(10.0, 190.0), 180.0);
}

#[test]
fn the_hover_veil_lands_on_the_hover_colours_over_base_and_plate() {
    use super::palette::{HOVER_VEIL_ON_PLATE, HOVER_VEIL_ON_SURFACE};
    let over = |under: Rgb8, veil: Rgb8, strength: f32| {
        let channel = |under: u8, veil: u8| {
            (f32::from(under) + (f32::from(veil) - f32::from(under)) * strength).round() as i32
        };
        [
            channel(under.red, veil.red),
            channel(under.green, veil.green),
            channel(under.blue, veil.blue),
        ]
    };
    let close = |measured: [i32; 3], expected: Rgb8| {
        let expected = [i32::from(expected.red), i32::from(expected.green), i32::from(expected.blue)];
        measured.iter().zip(expected).all(|(measured, expected)| (measured - expected).abs() <= 1)
    };
    for preset in AccentPreset::ALL {
        let palette = preset_palette(preset);
        let veil = rgb(palette.hover_veil);
        let on_base = over(rgb(palette.surface_base), veil, HOVER_VEIL_ON_SURFACE);
        assert!(close(on_base, rgb(palette.surface_control)), "{preset:?} {on_base:?}");
        let on_plate = over(rgb(palette.plate_rest), veil, HOVER_VEIL_ON_PLATE);
        assert!(close(on_plate, rgb(palette.plate_hover)), "{preset:?} {on_plate:?}");
    }
}

#[test]
fn every_curated_accent_passes_the_refusing_rules_on_every_family_and_at_the_seed_extremes() {
    use super::surfaces::{clamp_surface_seed, clamp_text_seed};
    use super::{SurfaceChoice, SurfaceFamily};
    let mut surfaces: Vec<SurfaceChoice> = [SurfaceFamily::Warm, SurfaceFamily::Graphite, SurfaceFamily::Void]
        .into_iter()
        .map(SurfaceChoice::Family)
        .collect();
    // Black, and the lightest a warm and a cold full colour clamp to.
    for seed in [Rgb8::new(0, 0, 0), Rgb8::new(0xFF, 0x80, 0x00), Rgb8::new(0x00, 0x80, 0xFF)] {
        surfaces.push(SurfaceChoice::Seed(clamp_surface_seed(seed, Ground::Dark)));
    }
    // The darkest grey and the most colourful text seeds clamp to, and white.
    let texts = [
        None,
        Some(clamp_text_seed(Rgb8::new(0, 0, 0), Ground::Dark)),
        Some(clamp_text_seed(Rgb8::new(0xFF, 0xC0, 0x00), Ground::Dark)),
        Some(Rgb8::new(0xFF, 0xFF, 0xFF)),
    ];
    for surfaces in surfaces {
        for text in texts {
            for preset in AccentPreset::ALL {
                let choice = ThemeChoice {
                    accent: AccentChoice::Preset(preset),
                    ground: Ground::Dark,
                    surfaces,
                    text,
                };
                let (palette, refusals) = Palette::resolve(&choice);
                assert!(refusals.is_empty(), "{choice:?}: {refusals:?}");
                for check in check_theme(&palette).checks {
                    let is_refusing_rule = check.kind != CheckKind::ActiveLineVersusAccent;
                    assert!(!is_refusing_rule || check.passes, "{choice:?}: {check:?}");
                }
            }
        }
    }
}

#[test]
fn a_seed_is_clamped_into_its_range_and_the_families_are_exact() {
    use super::surfaces::{clamp_surface_seed, clamp_text_seed};
    use super::{SURFACE_LIGHTNESS, SurfaceChoice, SurfaceFamily, TEXT_LIGHTNESS};
    let bright = clamp_surface_seed(Rgb8::new(0xFF, 0x80, 0x00), Ground::Dark).to_hsl();
    assert!(bright.lightness <= SURFACE_LIGHTNESS.1 + 0.005, "{bright:?}");
    let dark_text = clamp_text_seed(Rgb8::new(0x40, 0x40, 0x40), Ground::Dark).to_hsl();
    assert!(dark_text.lightness >= TEXT_LIGHTNESS.0 - 0.005, "{dark_text:?}");
    let graphite = ThemeChoice {
        surfaces: SurfaceChoice::Family(SurfaceFamily::Graphite),
        ..ThemeChoice::with_accent(AccentChoice::Preset(AccentPreset::Corridor))
    };
    let palette = Palette::resolve(&graphite).0;
    assert_eq!(rgb(palette.surface_base), Rgb8::new(0x10, 0x12, 0x16));
    assert_eq!(rgb(palette.text_primary), rgb(Palette::CORRIDOR.text_primary));
}

#[test]
fn a_custom_accent_that_fails_on_the_surfaces_drawn_falls_back_to_corridor() {
    use super::color_math::Hsl;
    use super::{SurfaceChoice, accent_verdict};
    let light = SurfaceChoice::Seed(Rgb8::new(0x2A, 0x1A, 0x0A));
    let failing = (40..80)
        .map(|step| {
            Hsl {
                hue: 265.0,
                saturation: 0.6,
                lightness: step as f32 / 100.0,
            }
            .to_rgb8()
        })
        .find(|accent| {
            let choice = ThemeChoice {
                accent: AccentChoice::Custom(*accent),
                ground: Ground::Dark,
                surfaces: light,
                text: None,
            };
            accent_verdict(*accent).is_ok() && !Palette::resolve(&choice).1.is_empty()
        })
        .expect("an accent readable on Warm but not on the lightest surfaces");
    let choice = ThemeChoice {
        accent: AccentChoice::Custom(failing),
        ground: Ground::Dark,
        surfaces: light,
        text: None,
    };
    let (palette, refusals) = Palette::resolve(&choice);
    assert_eq!(refusals[0].failed, CheckKind::AccentOnPanels);
    assert_eq!(rgb(palette.accent), rgb(Palette::CORRIDOR.accent));
}
