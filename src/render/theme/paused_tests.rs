//! The tests of the paused call's colour: its exact value on each family, the
//! move to lavender beside a blue accent and only then, its contrast on every
//! surface, and the two checks that never refuse an accent.

use super::color_math::{Hsl, contrast_ratio, hue_distance_degrees};
use super::derive::{palette_on, preset_palette};
use super::guards::{CheckKind, check_theme};
use super::surfaces::paused_hue;
use super::{
    AccentChoice, AccentPreset, Ground, Palette, Rgb8, SurfaceChoice, SurfaceFamily, ThemeChoice,
};

fn rgb(color: crate::render::color::Color) -> Rgb8 {
    Rgb8::from_color(color)
}

fn on(family: SurfaceFamily, accent: AccentChoice) -> Palette {
    let choice = ThemeChoice {
        accent,
        ground: Ground::Dark,
        surfaces: SurfaceChoice::Family(family),
        text: None,
    };
    Palette::resolve(&choice).0
}

fn saturated(hue: f32, saturation: f32) -> Hsl {
    Hsl { hue, saturation, lightness: 0.55 }
}

#[test]
fn the_paused_blue_is_exact_on_each_family_and_lavender_beside_ion() {
    let corridor = AccentChoice::Preset(AccentPreset::Corridor);
    assert_eq!(rgb(on(SurfaceFamily::Warm, corridor).status_paused), Rgb8::new(0x50, 0x83, 0xBD));
    assert_eq!(rgb(on(SurfaceFamily::Graphite, corridor).status_paused), Rgb8::new(0x53, 0x85, 0xBE));
    assert_eq!(rgb(on(SurfaceFamily::Void, corridor).status_paused), Rgb8::new(0x46, 0x7C, 0xB9));
    let ion = AccentChoice::Preset(AccentPreset::Ion);
    assert_eq!(rgb(on(SurfaceFamily::Warm, ion).status_paused), Rgb8::new(0x9C, 0x6B, 0xC7));
    assert_eq!(Palette::CORRIDOR.status_paused, preset_palette(AccentPreset::Corridor).status_paused);
}

#[test]
fn of_the_presets_only_ion_moves_the_paused_call() {
    for preset in AccentPreset::ALL {
        let paused = rgb(preset_palette(preset).status_paused).to_hsl().hue;
        let lavender = preset == AccentPreset::Ion;
        let expected = if lavender { 272.0 } else { 212.0 };
        assert!(hue_distance_degrees(paused, expected) < 2.0, "{preset:?}: {paused}");
    }
}

#[test]
fn the_paused_call_moves_only_inside_forty_degrees_and_only_when_lavender_is_farther() {
    assert_eq!(paused_hue(saturated(172.0, 0.6)), 212.0, "exactly forty degrees away stays");
    assert_eq!(paused_hue(saturated(173.0, 0.6)), 272.0);
    assert_eq!(paused_hue(saturated(252.0, 0.6)), 212.0, "forty on the lavender side");
    assert_eq!(paused_hue(saturated(241.0, 0.6)), 272.0, "lavender a degree farther");
    assert_eq!(paused_hue(saturated(243.0, 0.6)), 212.0, "lavender is nearer");
    assert_eq!(paused_hue(saturated(242.0, 0.6)), 212.0, "as near either way");
    assert_eq!(paused_hue(saturated(212.0, 0.6)), 272.0);
    assert_eq!(paused_hue(saturated(212.0, 0.15)), 272.0, "faintly coloured still counts");
    assert_eq!(paused_hue(saturated(212.0, 0.149)), 212.0, "a grey accent never moves it");
    for degree in 0..360 {
        let accent = saturated(degree as f32, 0.7);
        let (blue, lavender) = (hue_distance_degrees(accent.hue, 212.0), hue_distance_degrees(accent.hue, 272.0));
        let expected = if blue < 40.0 && lavender > blue { 272.0 } else { 212.0 };
        assert_eq!(paused_hue(accent), expected, "{degree}");
    }
}

#[test]
fn the_paused_call_reads_on_every_surface_and_its_checks_never_refuse_an_accent() {
    let mut surfaces: Vec<SurfaceChoice> = [SurfaceFamily::Warm, SurfaceFamily::Graphite, SurfaceFamily::Void]
        .into_iter()
        .map(SurfaceChoice::Family)
        .collect();
    surfaces.push(SurfaceChoice::Seed(Rgb8::new(0x1E, 0x24, 0x2E)));
    let custom = (0..36).map(|step| AccentChoice::Custom(saturated(step as f32 * 10.0, 0.7).to_rgb8()));
    let accents: Vec<AccentChoice> = AccentPreset::ALL.into_iter().map(AccentChoice::Preset).chain(custom).collect();
    for surfaces in surfaces {
        for accent in &accents {
            let choice = ThemeChoice { accent: *accent, ground: Ground::Dark, surfaces, text: None };
            let (palette, refusals) = Palette::resolve(&choice);
            let checks = check_theme(&palette);
            let readable = checks.check(CheckKind::PausedOnPanels).expect("measured");
            assert!(readable.passes && readable.minimum == 4.5, "{choice:?}: {readable:?}");
            assert!(refusals.iter().all(|refusal| refusal.failed != CheckKind::PausedVersusAccent), "{choice:?}");
            assert!(refusals.iter().all(|refusal| refusal.failed != CheckKind::PausedOnPanels), "{choice:?}");
        }
    }
}

#[test]
fn the_paused_recording_is_the_mockups_amber_and_reads_on_every_surface() {
    let amber = Rgb8::new(0xF5, 0xC5, 0x18);
    assert_eq!(rgb(Palette::CORRIDOR.recording_paused), amber);
    for family in [SurfaceFamily::Warm, SurfaceFamily::Graphite, SurfaceFamily::Void] {
        for preset in AccentPreset::ALL {
            let palette = on(family, AccentChoice::Preset(preset));
            assert_eq!(rgb(palette.recording_paused), amber, "{family:?} {preset:?}");
            let ratio = contrast_ratio(amber, rgb(palette.surface_raised));
            assert!(ratio >= 4.5, "{family:?}: {ratio}");
        }
    }
}

#[test]
fn the_distance_check_measures_the_paused_hue_against_the_accent_and_spares_grey() {
    let measured = |accent: Rgb8| {
        let palette = palette_on(Palette::CORRIDOR, Ground::Dark, AccentChoice::Custom(accent));
        *check_theme(&palette).check(CheckKind::PausedVersusAccent).expect("measured")
    };
    let corridor = measured(Rgb8::new(0xF2, 0x8C, 0x28));
    assert!(corridor.passes && corridor.minimum == 40.0, "{corridor:?}");
    assert!((corridor.measured - 180.0).abs() < 4.0, "{corridor:?}");
    let blue = measured(saturated(212.0, 0.7).to_rgb8());
    assert!(blue.passes && blue.measured >= 58.0, "moved to lavender: {blue:?}");
    let between = measured(saturated(242.0, 0.7).to_rgb8());
    assert!(!between.passes && between.measured < 40.0, "neither hue is far enough: {between:?}");
    let light = Hsl { lightness: 0.72, ..saturated(242.0, 0.7) }.to_rgb8();
    assert!(!measured(light).passes);
    let choice = ThemeChoice::with_accent(AccentChoice::Custom(light));
    assert!(Palette::resolve(&choice).1.is_empty(), "the check never refuses");
    let grey = measured(Hsl { hue: 212.0, saturation: 0.1, lightness: 0.8 }.to_rgb8());
    assert!(grey.passes && grey.measured < 40.0, "{grey:?}");
}

#[test]
fn the_seven_older_checks_keep_their_order_and_the_paused_ones_follow() {
    let kinds: Vec<CheckKind> = check_theme(&Palette::CORRIDOR).checks.iter().map(|check| check.kind).collect();
    assert_eq!(
        kinds,
        [
            CheckKind::TextOnPanels,
            CheckKind::HintsOnPanels,
            CheckKind::AccentOnPanels,
            CheckKind::TextOnAccent,
            CheckKind::AccentVersusAlert,
            CheckKind::AlertOnPanels,
            CheckKind::ActiveLineVersusAccent,
            CheckKind::PausedOnPanels,
            CheckKind::PausedVersusAccent,
        ]
    );
}
