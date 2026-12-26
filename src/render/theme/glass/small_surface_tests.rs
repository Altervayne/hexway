//! The coloured inks of the small surfaces and the fills under them read in
//! every material; in a look without glass each is its plain role,
//! moved only where the role falls short.

use super::{GlassMaterial, glass_palettes};
use crate::render::color::Color;
use crate::render::theme::{
    AccentChoice, AccentPreset, Ground, PLATE_ALPHA, Palette, Rgb8, SurfaceChoice, SurfaceFamily, ThemeChoice, contrast_ratio,
};

fn over(top: Color, under: Rgb8) -> Rgb8 {
    let mixed = |own: u8, below: u8| (f32::from(own) * top.alpha + f32::from(below) * (1.0 - top.alpha)).round() as u8;
    let own = Rgb8::from_color(top);
    Rgb8::new(mixed(own.red, under.red), mixed(own.green, under.green), mixed(own.blue, under.blue))
}

/// Each ink, what it is, and the grounds it is written on.
fn written_on(palette: &Palette) -> Vec<(&'static str, Color, Vec<Rgb8>)> {
    let solid = Rgb8::from_color;
    let raised = [palette.surface_raised, palette.raised_top, palette.raised_bottom].map(solid);
    let washed = raised.map(|ground| over(palette.accent_wash, ground)).to_vec();
    let plate = [Rgb8::new(255, 255, 255), Rgb8::new(0, 0, 0)].map(|under| over(palette.surface_base.with_alpha(PLATE_ALPHA), under)).to_vec();
    let written = palette.written;
    let fills = [palette.accent, palette.accent_hover, palette.accent_pressed].map(solid).to_vec();
    vec![
        ("words on the accent", palette.on_accent, fills),
        ("the accent on its wash", written.accent, washed.clone()),
        ("main text on the wash", palette.text_primary, washed),
        ("the accent on a plate", written.accent, plate.clone()),
        ("main text on a plate", palette.text_primary, plate.clone()),
        ("second text on a plate", palette.text_secondary, plate),
        ("an alert on a button", written.critical, [palette.surface_control, palette.plate_hover, palette.surface_pressed].map(solid).to_vec()),
        ("words on an alert", written.on_critical, vec![solid(palette.status_critical)]),
        ("a pause in words", written.recording_paused, raised.to_vec()),
        ("an initial on its plate", palette.text_primary, vec![solid(palette.stroke_strong)]),
        ("an unavailable item", palette.text_secondary, vec![solid(palette.surface_base)]),
    ]
}

fn assert_written(name: &str, palette: &Palette) {
    for (what, ink, grounds) in written_on(palette) {
        for ground in grounds {
            let reached = contrast_ratio(Rgb8::from_color(ink), ground);
            assert!(reached >= 4.5, "{name}: {what} {reached:.2} on {}", ground.hex_text());
        }
    }
}

#[test]
fn whatever_a_small_surface_writes_reads_in_every_material_accent_and_lens() {
    let step = |index: u32| (index * 51) as u8;
    let lenses = (0..216).map(|index| GlassMaterial::Lens(Rgb8::new(step(index / 36), step(index / 6 % 6), step(index % 6))));
    for ground in Ground::ALL {
        for material in [GlassMaterial::Frosted, GlassMaterial::Smoked, GlassMaterial::Lens(Rgb8::new(0xF2, 0x8C, 0x28))] {
            for accent in AccentPreset::ALL {
                let palette = glass_palettes(material, ground, AccentChoice::Preset(accent)).panel;
                assert_written(&format!("{material:?} {ground:?} {accent:?}"), &palette);
            }
        }
        for material in lenses.clone() {
            let palette = glass_palettes(material, ground, AccentChoice::Preset(AccentPreset::Corridor)).panel;
            assert_written(&format!("{material:?} {ground:?}"), &palette);
        }
    }
}

/// Holds `palette`'s written inks to the floor, each still its role where the
/// role holds it.
fn assert_plain(name: &str, palette: &Palette) {
    let solid = |colours: &[Color]| colours.iter().map(|colour| Rgb8::from_color(*colour)).collect::<Vec<_>>();
    let raised = solid(&[palette.surface_raised, palette.raised_top, palette.raised_bottom]);
    let buttons = solid(&[palette.surface_control, palette.plate_hover, palette.surface_pressed]);
    let least = |ink: Color, grounds: &[Rgb8]| {
        grounds.iter().map(|ground| contrast_ratio(Rgb8::from_color(ink), *ground)).fold(f32::MAX, f32::min)
    };
    let written = palette.written;
    for (what, ink, role, grounds) in [
        ("an alert", written.critical, palette.status_critical, [raised.clone(), buttons].concat()),
        ("a pause", written.recording_paused, palette.recording_paused, raised.clone()),
        ("the accent on its wash", written.accent, palette.accent, raised.iter().map(|ground| over(palette.accent_wash, *ground)).collect()),
        ("words on an alert", written.on_critical, palette.text_primary, solid(&[palette.status_critical])),
    ] {
        assert!(least(ink, &grounds) >= 4.5, "{name}: {what} reads {:.2}", least(ink, &grounds));
        assert_eq!(ink == role, least(role, &grounds) >= 4.5, "{name}: {what} moves only where its role falls short");
    }
}

#[test]
fn without_glass_every_written_ink_reads_and_each_role_that_already_did_is_kept() {
    for (name, palette) in [("dark", Palette::CORRIDOR), ("light", Palette::CORRIDOR_LIGHT)] {
        assert_plain(name, &palette);
    }
    let families = [SurfaceFamily::Warm, SurfaceFamily::Graphite, SurfaceFamily::Void].into_iter().chain(SurfaceFamily::LIGHT);
    let choices = families.map(|family| (family.ground(), SurfaceChoice::Family(family)));
    let seeds = Ground::ALL.map(|ground| (ground, SurfaceChoice::Seed(Rgb8::new(0x30, 0x50, 0x80))));
    for (ground, surfaces) in choices.chain(seeds) {
        for accent in AccentPreset::ALL {
            for text in [None, Some(Rgb8::new(0x80, 0x90, 0xA0))] {
                let palette = Palette::resolve(&ThemeChoice { accent: AccentChoice::Preset(accent), ground, surfaces, text }).0;
                assert_plain(&format!("{ground:?} {surfaces:?} {accent:?} {text:?}"), &palette);
            }
        }
    }
}
