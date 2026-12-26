//! What a bar and a dock promise over glass, measured over white, black and
//! the pure colours behind, in eight-bit colour as it is blended: their text,
//! icons, badges and marks, on the bare tint and on every plate and call.

use super::bar::{CallShares, GlassBar, glass_bar};
use super::colour::{Levels, apart, contrast, levels};
use super::solved::glass_tints;
use super::solver::GlassMaterial;
use crate::render::color::Color;
use crate::render::theme::{AccentChoice, AccentPreset, Ground, Palette, Rgb8};

/// The least a text, and a mark, keeps on what it stands on.
const TEXT: f64 = 4.5;
const MARK: f64 = 3.0;

const BEHIND: [(u8, u8, u8); 9] = [
    (255, 255, 255), (0, 0, 0), (128, 128, 128), (255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0), (0, 255, 255), (255, 0, 255),
];

fn materials() -> Vec<GlassMaterial> {
    let lenses = [0xF28C28, 0x1546FF, 0x2F9E62, 0xE0567F, 0x808080, 0xF3EBDD, 0x1C2430, 0xFF0000, 0x00FF00, 0x0000FF];
    let lens = |value: u32| GlassMaterial::Lens(Rgb8::new((value >> 16) as u8, (value >> 8) as u8, value as u8));
    [GlassMaterial::Frosted, GlassMaterial::Smoked].into_iter().chain(lenses.map(lens)).collect()
}

fn accents() -> impl Iterator<Item = AccentChoice> {
    let own = [Rgb8::new(0xF3, 0xEB, 0xDD), Rgb8::new(0x15, 0x46, 0xFF)].map(AccentChoice::Custom);
    AccentPreset::ALL.into_iter().map(AccentChoice::Preset).chain(own)
}

/// Every bar the glass draws, by name.
fn every_bar() -> impl Iterator<Item = (String, GlassBar)> {
    let grounds = || materials().into_iter().flat_map(|material| Ground::ALL.map(|ground| (material, ground)));
    grounds().flat_map(|(material, ground)| {
        accents().map(move |accent| (format!("{material:?} {ground:?} {accent:?}"), glass_bar(material, ground, accent)))
    })
}

/// `layers` drawn one after another into a premultiplied surface, and that
/// over `behind`, each step rounded to eight bits.
fn shown(layers: &[Color], behind: Rgb8) -> Levels {
    let (mut colour, mut alpha) = ([0.0; 3], 0.0);
    for layer in layers {
        let share = f64::from(layer.alpha);
        let top = levels(Rgb8::from_color(*layer));
        colour = std::array::from_fn(|index| (top[index] * share + colour[index] * (1.0 - share)).round());
        alpha = (255.0 * share + alpha * (1.0 - share)).round();
    }
    let behind = levels(behind);
    std::array::from_fn(|index| (colour[index] + behind[index] * (255.0 - alpha) / 255.0).round())
}

/// The lowest contrast of `ink` on `layers` over anything.
fn least(ink: Color, layers: &[Color]) -> f64 {
    let ratio = |(red, green, blue)| contrast(levels(Rgb8::from_color(ink)), shown(layers, Rgb8::new(red, green, blue)));
    BEHIND.map(ratio).into_iter().fold(f64::MAX, f64::min)
}

fn assert_kept(name: &str, wanted: f64, layers: &[Color], inks: &[(&str, Color)]) {
    for (what, ink) in inks {
        let reached = least(*ink, layers);
        assert!(reached >= wanted, "{name}: {what} {reached:.2}, not {wanted}");
    }
}

fn texts(palette: &Palette) -> [(&'static str, Color); 3] {
    [("main text", palette.text_primary), ("second text", palette.text_secondary), ("third text", palette.text_tertiary)]
}

fn logo(palette: &Palette) -> [(&'static str, Color); 3] {
    [("the logo's brackets", palette.logo.brackets), ("its bar", palette.logo.bar), ("its motif", palette.logo.motif)]
}

#[test]
fn a_bar_s_text_icons_badges_and_marks_read_on_the_bare_tint_and_on_its_lit_edge() {
    for (name, glass) in every_bar() {
        let palette = &glass.bar;
        for ground in [&[glass.tint][..], &[glass.tint, glass.sheen], &[glass.tint, glass.island_sheen]] {
            assert_kept(&name, TEXT, ground, &texts(palette));
            assert_kept(&name, TEXT, ground, &[("a busy reading", palette.accent)]);
            let marks = [
                ("the active line", palette.active_line), ("an error's mark", palette.status_critical),
                ("a pause's mark", palette.status_paused), ("a meter", palette.meter_fill),
            ];
            assert_kept(&name, MARK, ground, &marks);
            assert_kept(&name, MARK, ground, &logo(palette));
        }
    }
}

#[test]
fn text_reads_on_every_plate_and_a_plate_shows() {
    for (name, glass) in every_bar() {
        for (plate, share) in [("rest", glass.rest), ("hovered", glass.hovered), ("open", glass.open)] {
            for sheen in [glass.sheen.with_alpha(0.0), glass.sheen, glass.island_sheen] {
                assert_kept(&format!("{name}, {plate}, sheen {}", sheen.alpha), TEXT, &[glass.tint, sheen, share], &texts(&glass.raised));
            }
            assert!(share.alpha >= 0.02, "{name}: a plate {plate} shows, {}", share.alpha);
        }
        // The pointer on a plate at rest: the veil makes up what is left.
        for sheen in [glass.sheen.with_alpha(0.0), glass.sheen, glass.island_sheen] {
            assert_kept(&name, TEXT, &[glass.tint, sheen, glass.rest, glass.rest], &texts(&glass.raised));
        }
        assert!(glass.open.alpha >= glass.hovered.alpha && glass.hovered.alpha > glass.rest.alpha, "{name}");
    }
}

#[test]
fn text_reads_on_a_call_at_the_top_of_its_breath_and_the_call_still_shows() {
    for (name, glass) in every_bar() {
        let calls = [
            ("an error", glass.calls.error),
            ("attention", glass.calls.attention),
            ("a pause", glass.calls.paused),
        ];
        for (what, CallShares { colour, plate, weak, breath_colour, breath }) in calls {
            for share in [plate, weak] {
                for sheen in [glass.sheen.with_alpha(0.0), glass.sheen, glass.island_sheen] {
                    let layers = [glass.tint, sheen, glass.rest, colour.with_alpha(share), breath_colour.with_alpha(breath)];
                    assert_kept(&format!("{name}, {what} at {share}, sheen {}", sheen.alpha), TEXT, &layers, &texts(&glass.raised));
                }
            }
            assert!(plate >= 0.12 && breath >= 0.01, "{name}: {what} shows, {plate} and {breath}");
            assert!(glass.thin.is_some() || (plate <= 0.30 && breath <= 0.12), "{name}: {what} is no louder than without glass");
        }
    }
}

/// How far `layers` look from the lens alone, over a grey.
fn stands_out(glass: &GlassBar, layers: &[Color]) -> f64 {
    let grey = Rgb8::new(128, 128, 128);
    let drawn: Vec<Color> = std::iter::once(glass.tint).chain(layers.iter().copied()).collect();
    apart(shown(&drawn, grey), shown(&[glass.tint], grey))
}

#[test]
fn on_a_lens_what_is_open_and_what_calls_stand_out_by_their_plates() {
    for (name, glass) in every_bar().filter(|(_, glass)| glass.thin.is_some()) {
        let grey = Rgb8::new(128, 128, 128);
        let open = stands_out(&glass, &[glass.open]);
        assert!(open >= 0.04, "{name}: an open plate, {open:.3}");
        for (what, call) in [("an error", glass.calls.error), ("attention", glass.calls.attention), ("a pause", glass.calls.paused)] {
            let faintest = stands_out(&glass, &[call.colour.with_alpha(call.weak)]);
            let beside = apart(shown(&[glass.tint, call.colour.with_alpha(call.weak)], grey), shown(&[glass.tint, glass.open], grey));
            // An accent may be close to the lens's own colour, and its call has a
            // mark besides.
            assert!(faintest >= if what == "attention" { 0.07 } else { 0.08 }, "{name}: {what}, {faintest:.3}");
            assert!(beside >= 0.11, "{name}: {what} is not taken for what is open, {beside:.3}");
        }
        let marks = [(glass.calls.error, glass.raised.status_critical), (glass.calls.paused, glass.raised.status_paused)];
        for (call, mark) in marks {
            assert_kept(&name, MARK, &[glass.tint, call.colour.with_alpha(call.plate)], &[("a call's mark on its plate", mark)]);
        }
        let plate = |call: CallShares| shown(&[glass.tint, call.colour.with_alpha(call.plate)], grey);
        let told = apart(plate(glass.calls.error), plate(glass.calls.paused));
        assert!(told >= 0.14, "{name}: an error is not taken for a pause, {told:.3}");
    }
}

#[test]
fn a_dock_s_rings_are_told_from_each_other_and_from_what_is_open_or_hovered() {
    for (name, glass) in every_bar() {
        let (rings, ink) = (glass.rings, glass.dock.text_primary);
        let calls = [("an error", rings.error), ("a pause", rings.paused), ("attention", rings.attention)];
        for grey in [0, 128, 255].map(|level| Rgb8::new(level, level, level)) {
            let glasses = [("the glass", vec![glass.dock_tint]), ("a hovered plate", vec![glass.dock_tint, glass.hovered]), ("an open plate", vec![glass.dock_tint, glass.open])];
            let plates = glasses.map(|(what, layers)| (what, shown(&layers, grey)));
            for (at, (what, ring)) in calls.into_iter().enumerate() {
                let ring = shown(&[ring], grey);
                let others = calls[..at].iter().map(|(other, colour)| (*other, shown(&[*colour], grey)));
                for (other, colour) in plates.iter().copied().chain(others) {
                    let told = apart(ring, colour);
                    // An accent without a colour of its own has less to give on a lens
                    // near black.
                    assert!(told >= if what == "attention" { 0.075 } else { 0.10 }, "{name} over {grey:?}: {what} is not taken for {other}, {told:.3}");
                }
            }
        }
        for (what, ring) in calls {
            let seen = contrast(levels(Rgb8::from_color(ink)), levels(Rgb8::from_color(ring))) >= MARK || least(ring, &[glass.dock_tint]) >= MARK;
            assert!(seen, "{name}: the mark of {what} at its ring");
        }
    }
}

#[test]
fn the_dock_marks_in_its_ink_and_what_calls_there_reads_too() {
    for (name, glass) in every_bar() {
        let palette = &glass.dock;
        for (what, ink) in [("the accent", palette.accent), ("the active line", palette.active_line), ("a lane", palette.text_secondary)] {
            assert_eq!(ink, palette.text_primary, "{name}: {what} is the ink's");
        }
        let marks = [("a mark", palette.text_primary), ("an error", palette.status_critical), ("a pause", palette.status_paused)];
        assert_kept(&name, MARK, &[glass.dock_tint], &marks);
    }
}

#[test]
fn a_bar_on_glass_is_the_tint_the_solver_found() {
    let tints = glass_tints(GlassMaterial::Smoked, Ground::Dark);
    let glass = glass_bar(GlassMaterial::Smoked, Ground::Dark, AccentChoice::Preset(AccentPreset::Corridor));
    assert_eq!((glass.tint.alpha, glass.dock_tint.alpha), (tints.bar.strength, tints.dock_strength));
    assert_eq!((glass.hovered.alpha, glass.open.alpha), (tints.bar.hovered, tints.bar.open));
    assert!(glass.thin.is_none() && glass.finish.beam.is_some(), "smoke has a beam and no wells");
    let lens = glass_bar(GlassMaterial::Lens(Rgb8::new(0x15, 0x46, 0xFF)), Ground::Dark, AccentChoice::Preset(AccentPreset::Corridor));
    assert!(lens.thin.is_some_and(|thin| thin.alpha < lens.tint.alpha) && lens.finish.beam.is_none());
}
