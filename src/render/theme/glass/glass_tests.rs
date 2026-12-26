//! What a material promises, measured: its contrast over anything, its opaque
//! colours, and the figures it is meant to solve to.

use super::colour::{BLACK, Levels, WHITE, contrast, levels, nudged, over, rounded};
use super::solver::{GlassSurface, MARK, ON_PLATE, TEXT_MAIN, TEXT_SECOND, TILE, lens};
use super::solved::glass_tints;
use super::{GlassMaterial, glass_palettes};
use crate::render::color::Color;
use crate::render::theme::color_math::relative_luminance;
use crate::render::theme::{
    AccentChoice, AccentPreset, Ground, Palette, Rgb8, SurfaceChoice, SurfaceFamily, ThemeChoice, contrast_ratio,
};

const fn hex(value: u32) -> Rgb8 {
    Rgb8::new((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

/// The seven lens colours the glass was judged in.
const LENSES: [(&str, Rgb8); 7] = [
    ("amber", hex(0xF28C28)),
    ("cobalt", hex(0x1546FF)),
    ("green", hex(0x2F9E62)),
    ("rose", hex(0xE0567F)),
    ("grey", hex(0x808080)),
    ("pearl", hex(0xF3EBDD)),
    ("ink", hex(0x1C2430)),
];

fn materials() -> Vec<(String, GlassMaterial, Ground)> {
    let mut all = Vec::new();
    for ground in Ground::ALL {
        all.push((format!("frosted {ground:?}"), GlassMaterial::Frosted, ground));
        all.push((format!("smoked {ground:?}"), GlassMaterial::Smoked, ground));
        all.extend(LENSES.map(|(name, colour)| (format!("lens {name} {ground:?}"), GlassMaterial::Lens(colour), ground)));
    }
    all
}

/// Every corner and middle of the colour cube, five steps a side.
fn cube() -> impl Iterator<Item = Rgb8> {
    let step = |index: u32| (index * 255 / 4) as u8;
    (0..125).map(move |index| Rgb8::new(step(index / 25), step(index / 5 % 5), step(index % 5)))
}

// ##############
// # Over glass #
// ##############

/// What is behind the glass: the two extremes, a grey and the pure colours.
const BEHIND: [Rgb8; 9] = [
    hex(0xFFFFFF), hex(0x000000), hex(0x808080), hex(0xFF0000), hex(0x00FF00),
    hex(0x0000FF), hex(0xFFFF00), hex(0x00FFFF), hex(0xFF00FF),
];

/// What shows where `surface`, its tint at `strength` and a plate of `share`
/// ink on it, lies over `behind`: an eight-bit premultiplied surface, blended
/// into eight bits again by the compositor.
fn shown(surface: &GlassSurface, strength: f32, share: f64, behind: Rgb8) -> Levels {
    let [alpha, plate] = [f64::from(strength), share].map(|part| (part * 255.0).round());
    let left = (alpha * (255.0 - plate) / 255.0).round() + plate;
    let (tint, ink, behind) = (levels(surface.tint), levels(surface.ink), levels(behind));
    std::array::from_fn(|index| {
        let tinted = (tint[index] * alpha / 255.0).round();
        let plated = (ink[index] * plate / 255.0).round() + (tinted * (255.0 - plate) / 255.0).round();
        plated + (behind[index] * (255.0 - left) / 255.0).round()
    })
}

/// The lowest contrast of `ink` over everything in `BEHIND`.
fn least(ink: Rgb8, surface: &GlassSurface, strength: f32, share: f64) -> f64 {
    let ratio = |behind: &Rgb8| contrast(levels(ink), shown(surface, strength, share, *behind));
    BEHIND.iter().map(ratio).fold(f64::MAX, f64::min)
}

fn assert_glass_reads(name: &str, material: GlassMaterial, ground: Ground) {
    let tints = glass_tints(material, ground);
    let main = if matches!(material, GlassMaterial::Lens(_)) { TEXT_SECOND } else { TEXT_MAIN };
    let (bar, panel) = (&tints.bar, &tints.panel);
    let plate = |surface: &GlassSurface, share: f32| least(surface.ink, surface, surface.strength, f64::from(share));
    // The white wash along the bar's lit edge, and the lens's darker foot under
    // the dock's marks.
    let washed = |ink: Rgb8, wash: Levels, share: f64, strength: f32| {
        let ratio = |behind: &Rgb8| contrast(levels(ink), over(wash, share, shown(bar, strength, 0.0, *behind)));
        BEHIND.iter().map(ratio).fold(f64::MAX, f64::min)
    };
    let foot = if matches!(material, GlassMaterial::Lens(_)) { 0.27 } else { 0.0 };
    let kept = [
        ("bar text at the lit edge", washed(bar.ink, WHITE, f64::from(bar.sheen), bar.strength), main),
        ("bar second text there", washed(bar.second_ink, WHITE, f64::from(bar.sheen), bar.strength), TEXT_SECOND),
        ("dock marks on the lens's foot", washed(bar.ink, nudged(levels(bar.tint), -0.2), foot, tints.dock_strength), MARK),
        ("bar text", least(bar.ink, bar, bar.strength, 0.0), main),
        ("bar second text", least(bar.second_ink, bar, bar.strength, 0.0), TEXT_SECOND),
        ("text on a hovered bar plate", plate(bar, bar.hovered), ON_PLATE),
        ("text on an open bar plate", plate(bar, bar.open), ON_PLATE),
        ("dock marks", least(bar.ink, bar, tints.dock_strength, 0.0), MARK),
        ("panel text", least(panel.ink, panel, panel.strength, 0.0), TEXT_MAIN),
        ("panel second text", least(panel.second_ink, panel, panel.strength, 0.0), TEXT_SECOND),
        ("text on a tile", least(panel.ink, panel, panel.strength, TILE), ON_PLATE),
        ("second text on a tile", least(panel.second_ink, panel, panel.strength, TILE), ON_PLATE),
        ("text on a hovered row", plate(panel, panel.hovered), ON_PLATE),
        ("text on an open row", plate(panel, panel.open), ON_PLATE),
    ];
    for (what, reached, wanted) in kept {
        assert!(reached >= wanted, "{name}: {what} {reached:.3}, not {wanted}");
    }
    assert!(bar.hovered >= 0.04 && bar.open >= bar.hovered, "{name}: a hovered plate shows");
}

#[test]
fn every_material_keeps_its_contrast_over_white_black_and_pure_colours() {
    for (name, material, ground) in materials() {
        assert_glass_reads(&name, material, ground);
    }
}

#[test]
fn any_colour_picked_for_the_lens_keeps_them_too() {
    for ground in Ground::ALL {
        for picked in cube() {
            assert_glass_reads(&format!("{} {ground:?}", picked.hex_text()), GlassMaterial::Lens(picked), ground);
        }
    }
}

/// A strength that holds on paper can fall short once drawn: at 84 percent,
/// second text on pearl's tiles reads 4.53, and 4.48 in eight-bit colour.
#[test]
fn a_strength_leaves_room_for_what_eight_bit_colour_rounds_away() {
    let panel = glass_tints(GlassMaterial::Lens(hex(0xF3EBDD)), Ground::Dark).panel;
    let on_paper = over(levels(panel.ink), TILE, over(levels(panel.tint), 0.84, WHITE));
    assert!(contrast(levels(panel.second_ink), on_paper) >= ON_PLATE);
    assert!(least(panel.second_ink, &panel, 0.84, TILE) < ON_PLATE);
    assert_eq!(percent(panel.strength), 85);
}

// ###########
// # Figures #
// ###########

fn percent(strength: f32) -> i32 {
    (strength * 100.0).round() as i32
}

#[test]
fn the_materials_solve_to_these_strengths() {
    // Bar, dock and panel, on the dark ground then the light one.
    let wanted = [
        ("frosted", GlassMaterial::Frosted, [[84, 56, 84], [76, 44, 88]]),
        ("smoked", GlassMaterial::Smoked, [[81, 54, 82], [82, 59, 88]]),
        ("amber", GlassMaterial::Lens(LENSES[0].1), [[80, 62, 83], [80, 62, 88]]),
        ("cobalt", GlassMaterial::Lens(LENSES[1].1), [[90, 65, 82], [90, 65, 88]]),
        ("green", GlassMaterial::Lens(LENSES[2].1), [[91, 74, 83], [91, 74, 88]]),
        ("rose", GlassMaterial::Lens(LENSES[3].1), [[90, 74, 83], [90, 74, 88]]),
        ("grey", GlassMaterial::Lens(LENSES[4].1), [[90, 73, 83], [90, 73, 88]]),
        ("pearl", GlassMaterial::Lens(LENSES[5].1), [[60, 50, 85], [60, 50, 88]]),
        ("ink", GlassMaterial::Lens(LENSES[6].1), [[70, 52, 82], [70, 52, 88]]),
    ];
    for (name, material, grounds) in wanted {
        for (ground, strengths) in Ground::ALL.into_iter().zip(grounds) {
            let tints = glass_tints(material, ground);
            let solved = [tints.bar.strength, tints.dock_strength, tints.panel.strength].map(percent);
            assert_eq!(solved, strengths, "{name} {ground:?}");
        }
    }
}

#[test]
fn a_lens_colour_moves_only_when_no_ink_reads_on_it() {
    for (picked, tint, dark_ink) in [
        (0xF28C28, 0xF28C28, true),
        (0xF3EBDD, 0xF3EBDD, true),
        (0x1C2430, 0x1C2430, false),
        (0x2F5BD8, 0x2751CD, false),
        (0x808080, 0x929292, true),
        (0xFF0000, 0xFE5A49, true),
    ] {
        let (solved, ink) = lens(hex(picked));
        assert_eq!(solved.hex_text(), hex(tint).hex_text());
        assert_eq!(contrast(levels(ink), BLACK) < 2.0, dark_ink, "{picked:06X}");
    }
}

// ############
// # Palettes #
// ############

/// Every role that carries text or a mark reads on every opaque ground it can
/// stand on.
fn assert_solid_reads(name: &str, palette: &Palette) {
    let ratio = |ink: Color, ground: Color| contrast_ratio(Rgb8::from_color(ink), Rgb8::from_color(ground));
    let grounds = [
        ("base", palette.surface_base), ("raised", palette.surface_raised), ("control", palette.surface_control),
        ("pressed", palette.surface_pressed), ("top", palette.raised_top), ("bottom", palette.raised_bottom),
        ("plate", palette.plate_rest), ("hovered plate", palette.plate_hover), ("pressed plate", palette.plate_pressed),
    ];
    for (title, ground) in grounds {
        for (role, ink) in [("main", palette.text_primary), ("second", palette.text_secondary), ("third", palette.text_tertiary)] {
            let reached = ratio(ink, ground);
            assert!(reached >= 4.5, "{name}: {role} text on {title} {reached:.2}");
        }
    }
    // The attention plate and an open button, over every ground of a bar.
    let wash = palette.accent_open;
    for (title, ground) in [("base", palette.surface_base), ("top", palette.raised_top), ("bottom", palette.raised_bottom)] {
        let ground = levels(Rgb8::from_color(ground));
        let washed = rounded(over(levels(Rgb8::from_color(wash)), f64::from(wash.alpha), ground)).to_color();
        for (role, ink) in [("main", palette.text_primary), ("second", palette.text_secondary)] {
            let reached = ratio(ink, washed);
            assert!(reached >= 4.5, "{name}: {role} text on the accent's wash over {title} {reached:.2}");
        }
    }
    assert!(wash.alpha >= 0.13, "{name}: the wash shows, {}", wash.alpha);
    let raised = palette.surface_raised;
    for (role, ink, wanted) in [
        ("accent", palette.accent, 4.5), ("alert", palette.status_critical, 4.5), ("paused", palette.status_paused, 4.5),
        ("active line", palette.active_line, 4.5), ("meter", palette.meter_fill, 2.5), ("disabled", palette.text_disabled, 1.7),
        ("brackets", palette.logo.brackets, 3.0), ("logo bar", palette.logo.bar, 3.0), ("motif", palette.logo.motif, 3.0),
    ] {
        let reached = ratio(ink, raised);
        assert!(reached >= wanted, "{name}: {role} {reached:.2}, not {wanted}");
    }
    let on_accent = ratio(palette.on_accent, palette.accent);
    assert!(on_accent >= 4.5, "{name}: text on the accent {on_accent:.2}");
}

#[test]
fn the_opaque_colours_read_for_every_material_accent_and_lens_colour() {
    let accents = AccentPreset::ALL.map(AccentChoice::Preset);
    for (name, material, ground) in materials() {
        for accent in accents {
            let palettes = glass_palettes(material, ground, accent);
            assert_solid_reads(&format!("{name}, {accent:?}, bar"), &palettes.bar);
            assert_solid_reads(&format!("{name}, {accent:?}, panel"), &palettes.panel);
            assert_eq!(palettes.panel.is_light(), ground == Ground::Light, "{name}: a panel keeps the mode's ground");
        }
    }
    for picked in cube() {
        for ground in Ground::ALL {
            let palettes = glass_palettes(GlassMaterial::Lens(picked), ground, accents[0]);
            assert_solid_reads(&format!("{} {ground:?}, bar", picked.hex_text()), &palettes.bar);
            assert_solid_reads(&format!("{} {ground:?}, panel", picked.hex_text()), &palettes.panel);
        }
    }
}

#[test]
fn the_bar_and_the_panels_stand_on_the_material_s_opaque_colours() {
    let corridor = AccentChoice::Preset(AccentPreset::Corridor);
    let smoked = glass_palettes(GlassMaterial::Smoked, Ground::Dark, corridor);
    assert_eq!(smoked.bar.surface_base, hex(0x1B1712).to_color());
    assert_eq!(smoked.panel.surface_raised, Palette::CORRIDOR.surface_raised, "smoke is the brand's own ground");
    assert_eq!(smoked.panel.accent, Palette::CORRIDOR.accent, "an accent that reads is kept");
    assert_eq!(smoked.panel.logo, Palette::CORRIDOR.logo);
    let lens = glass_palettes(GlassMaterial::Lens(hex(0x1546FF)), Ground::Dark, corridor);
    assert_eq!(lens.bar.surface_base, hex(0x1444FE).to_color());
    assert_eq!(lens.bar.accent, lens.bar.text_primary, "the lens's own colour cannot mark it");
    assert_eq!(lens.panel.surface_raised, hex(0x1B1712).to_color());
}

/// The text says which way a palette runs, since a lens of mid lightness takes
/// dark text. Every palette without glass answers as its base surface's
/// luminance does.
#[test]
fn a_palette_runs_the_way_its_text_does_and_without_glass_as_its_surface_says() {
    let accent = AccentChoice::Preset(AccentPreset::Corridor);
    for ground in Ground::ALL {
        let families = [SurfaceFamily::Warm, SurfaceFamily::Graphite, SurfaceFamily::Void].into_iter().chain(SurfaceFamily::LIGHT).filter(|family| family.ground() == ground);
        let surfaces: Vec<SurfaceChoice> = families.map(SurfaceChoice::Family).chain(cube().map(SurfaceChoice::Seed)).collect();
        for surfaces in surfaces {
            for text in std::iter::once(None).chain(cube().map(Some)) {
                let palette = Palette::resolve(&ThemeChoice { accent, ground, surfaces, text }).0;
                let light = relative_luminance(Rgb8::from_color(palette.surface_base)) > 0.5;
                assert_eq!(palette.is_light(), light, "{ground:?}, {surfaces:?}, {text:?}");
                assert_eq!(light, ground == Ground::Light);
            }
        }
        for picked in cube() {
            let bar = glass_palettes(GlassMaterial::Lens(picked), ground, accent).bar;
            assert_eq!(bar.is_light(), bar.text_primary != Color::from_rgb8(255, 255, 255), "{}", picked.hex_text());
        }
    }
}

/// The colours between the cube's, and the mid-tones the wash weighs on most.
#[test]
fn text_reads_on_a_call_and_an_open_button_whatever_the_lens() {
    let step = |index: u32| (index * 51) as u8;
    let between = (0..216).map(|index| Rgb8::new(step(index / 36), step(index / 6 % 6), step(index % 6)));
    for picked in between.chain([hex(0xFF22EE), hex(0x009687), hex(0x1E87A5), hex(0x2F9E62)]) {
        let palettes = glass_palettes(GlassMaterial::Lens(picked), Ground::Dark, AccentChoice::Preset(AccentPreset::Corridor));
        assert_solid_reads(&format!("{}, bar", picked.hex_text()), &palettes.bar);
        assert_solid_reads(&format!("{}, panel", picked.hex_text()), &palettes.panel);
    }
}
