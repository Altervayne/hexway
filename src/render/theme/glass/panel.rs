//! What a menu, a preview and a panel draw with over glass. Their ground is
//! the material's neutral tint at the strength that holds text over anything;
//! every plate, line and track on it is ink over whatever shows through, and
//! every colour that is read is moved until it reads there. What stands on an
//! opaque ground of its own inside a panel keeps the opaque colours.

// -- Crate Imports --
use super::super::color_math::Rgb8;
use super::super::derive::AccentChoice;
use super::super::ground::Ground;
use super::super::palette::Palette;
use super::bar::{DISABLED, GlassCalls, HAIRLINE, STRONG_LINE, TRACK};
use super::calls::call_shares;
use super::colour::{Levels, contrast, levels, over, rounded};
use super::finish::{GlassFinish, glass_finish};
use super::palettes::{glass_palettes, shades};
use super::solved::glass_tints;
use super::solver::{GlassMaterial, GlassSurface, ON_PLATE, TILE, kept, worst};
use crate::render::color::Color;

/// Everything a panel draws with while its window has glass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassPanel {
    /// The panel's palette: its raised ground is the bare tint, and what is
    /// laid on that is ink.
    pub palette: Palette,
    /// The same for what stands on a plate: all its text in the main ink.
    pub raised: Palette,
    /// For what stands on an opaque ground inside the panel.
    pub opaque: Palette,
    /// What sets an app's own rows apart in a menu.
    pub well: Color,
    /// What sets a part of the panel back: its tint once more.
    pub aside: Color,
    pub finish: GlassFinish,
    pub calls: GlassCalls,
}

/// What a panel of `material` on `ground` draws with over glass, the person's
/// accent being `accent`.
pub fn glass_panel(material: GlassMaterial, ground: Ground, accent: AccentChoice) -> GlassPanel {
    let surface = glass_tints(material, ground).panel;
    let opaque = glass_palettes(material, ground, accent).panel;
    let palette = over_panel(&opaque, &surface);
    let call = |colour: Color, wanted| call_shares(colour, &surface, wanted);
    let calls = GlassCalls {
        error: call(palette.status_critical, (0.30, 0.06, 0.0)),
        attention: call(palette.accent, {
            let wash = opaque.accent_open.alpha.max(0.13);
            (wash, wash, 0.0)
        }),
        paused: call(palette.status_paused, (0.24, 0.05, 0.0)),
    };
    let ink = levels(surface.ink);
    let pressed = (ink, f64::from(surface.open));
    let lit = (levels(Rgb8::from_color(calls.attention.colour)), f64::from(calls.attention.plate));
    let on_plate = |colour: Color| read_on(colour, &surface, &[pressed, lit]);
    let raised = with_accent(
        Palette {
            text_secondary: palette.text_primary,
            text_tertiary: palette.text_primary,
            status_critical: on_plate(opaque.status_critical),
            ..palette
        },
        on_plate(opaque.accent),
    );
    GlassPanel {
        palette,
        raised,
        opaque,
        well: surface.ink.to_color().with_alpha(TILE as f32),
        aside: surface.tint.to_color().with_alpha(if ground == Ground::Light { 0.55 } else { 0.4 }),
        finish: glass_finish(material, ground, &surface),
        calls,
    }
}

/// `opaque` for the bare tint of `surface`.
fn over_panel(opaque: &Palette, surface: &GlassSurface) -> Palette {
    let ink = surface.ink.to_color();
    let tint = surface.tint.to_color().with_alpha(surface.strength);
    let read = |colour: Color| read_on(colour, surface, &[(levels(surface.ink), 0.0)]);
    let drawn = Palette {
        surface_raised: tint,
        raised_top: tint,
        raised_bottom: tint,
        surface_control: ink.with_alpha(surface.hovered),
        surface_pressed: ink.with_alpha(surface.open),
        glass_lip: ink.with_alpha(0.0),
        meter_track: ink.with_alpha(TRACK),
        meter_fill: surface.second_ink.to_color(),
        stroke_subtle: ink.with_alpha(HAIRLINE),
        stroke_strong: ink.with_alpha(STRONG_LINE),
        text_selection: held_selection(opaque.text_selection, surface),
        text_disabled: ink.with_alpha(DISABLED),
        active_line: ink,
        status_critical: read(opaque.status_critical),
        status_paused: read(opaque.status_paused),
        plate_rest: ink.with_alpha(TILE as f32),
        plate_hover: ink.with_alpha(surface.hovered),
        plate_pressed: ink.with_alpha(surface.open),
        ..*opaque
    };
    with_accent(drawn, read(opaque.accent))
}

/// The wash behind selected text, down to what leaves that read in a field.
fn held_selection(wash: Color, surface: &GlassSurface) -> Color {
    let (ink, drawn) = (levels(surface.ink), levels(Rgb8::from_color(wash)));
    let reads = |share: f32| {
        let measure = |body| kept(ink, over(drawn, f64::from(share), over(ink, f64::from(surface.hovered), body)));
        worst(measure, levels(surface.tint), f64::from(surface.strength), f64::from(surface.sheen)) >= ON_PLATE
    };
    let held = (0..=100).rev().map(|part| wash.alpha * part as f32 / 100.0).find(|share| reads(*share));
    wash.with_alpha(held.unwrap_or(0.0))
}

/// `palette` with its accent moved to `accent`, and what is written on it in
/// the text or the ground colour that reads best there.
fn with_accent(palette: Palette, accent: Color) -> Palette {
    let of = |colour: Color| levels(Rgb8::from_color(colour));
    let inks = [palette.on_accent, palette.text_primary, palette.surface_base];
    let read = inks.into_iter().max_by(|one, other| contrast(of(*one), of(accent)).total_cmp(&contrast(of(*other), of(accent))));
    let on_accent = if contrast(of(palette.on_accent), of(accent)) >= ON_PLATE { palette.on_accent } else { read.unwrap_or(palette.on_accent) };
    // A fill under the pointer comes back toward the accent until it reads.
    let held = |fill: Color| {
        let back = |part: u8| over(of(accent), f64::from(part) / 20.0, of(fill));
        let read = (0..=20).map(back).find(|shade| contrast(of(on_accent), *shade) >= ON_PLATE);
        read.map_or(accent, |shade| rounded(shade).to_color())
    };
    Palette { accent, accent_hover: held(palette.accent_hover), accent_pressed: held(palette.accent_pressed), on_accent, ..palette }
}

/// `colour`, or its first shade toward the ink that is read under each of
/// `plates`, a colour and its share, over anything; the ink when none is.
fn read_on(colour: Color, surface: &GlassSurface, plates: &[(Levels, f64)]) -> Color {
    let reads = |shade: &Rgb8| {
        plates.iter().all(|(plate, share)| {
            let measure = |body| kept(levels(*shade), over(*plate, *share, body));
            worst(measure, levels(surface.tint), f64::from(surface.strength), f64::from(surface.sheen)) >= ON_PLATE
        })
    };
    shades(Rgb8::from_color(colour), surface).find(reads).unwrap_or(surface.ink).to_color()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GlassPanel, glass_panel};
    use crate::render::Color;
    use crate::render::theme::{AccentChoice, AccentPreset, GlassMaterial, Ground, Rgb8, contrast_ratio};

    const UNDER: [Rgb8; 2] = [Rgb8::new(255, 255, 255), Rgb8::new(0, 0, 0)];

    fn over(top: Color, under: Rgb8) -> Rgb8 {
        let mixed = |own: u8, below: u8| (f32::from(own) * top.alpha + f32::from(below) * (1.0 - top.alpha)).round() as u8;
        let own = Rgb8::from_color(top);
        Rgb8::new(mixed(own.red, under.red), mixed(own.green, under.green), mixed(own.blue, under.blue))
    }

    /// The lowest contrast of `ink` on `layers`, lowest first, over anything.
    fn least(ink: Color, layers: &[Color]) -> f32 {
        let on = |under: Rgb8| contrast_ratio(Rgb8::from_color(ink), layers.iter().fold(under, |under, layer| over(*layer, under)));
        UNDER.into_iter().map(on).fold(f32::MAX, f32::min)
    }

    fn every() -> impl Iterator<Item = (String, GlassPanel)> {
        let lens = |red, green, blue| GlassMaterial::Lens(Rgb8::new(red, green, blue));
        let materials = [
            GlassMaterial::Frosted,
            GlassMaterial::Smoked,
            lens(0xF2, 0x8C, 0x28),
            lens(0x15, 0x46, 0xFF),
            lens(0xFF, 0xFF, 0x00),
            lens(0x80, 0x80, 0x80),
        ];
        let accents = AccentPreset::ALL.map(AccentChoice::Preset);
        materials.into_iter().flat_map(move |material| {
            Ground::ALL.into_iter().flat_map(move |ground| {
                accents.into_iter().map(move |accent| (format!("{material:?}, {ground:?}, {accent:?}"), glass_panel(material, ground, accent)))
            })
        })
    }

    #[test]
    fn everything_read_on_a_panel_holds_over_white_and_black_at_rest_marked_pressed_and_calling() {
        for (name, panel) in every() {
            let (palette, raised) = (panel.palette, panel.raised);
            let tint = palette.surface_raised;
            assert!(least(palette.text_primary, &[tint]) >= 5.5, "{name}: main text");
            for (what, ink) in [("second text", palette.text_secondary), ("a note", palette.text_tertiary)] {
                assert!(least(ink, &[tint]) >= 4.6, "{name}: {what}");
                assert!(least(ink, &[tint, panel.well]) >= 4.5, "{name}: {what} in the well");
                assert!(least(ink, &[tint, panel.aside]) >= 4.6, "{name}: {what} on the part set back");
                assert!(least(ink, &[tint, panel.aside, panel.well]) >= 4.5, "{name}: {what} in a well there");
            }
            for (what, ink) in [("the accent", palette.accent), ("a warning", palette.status_critical)] {
                assert!(least(ink, &[tint]) >= 4.5, "{name}: {what}");
            }
            for plate in [palette.surface_control, palette.surface_pressed] {
                for ink in [raised.text_primary, raised.text_secondary, raised.text_tertiary, raised.accent, raised.status_critical] {
                    assert!(least(ink, &[tint, plate]) >= 4.5, "{name}: {ink:?} on {plate:?}");
                }
            }
            assert!(least(raised.text_primary, &[tint, panel.well, palette.surface_control]) >= 4.5, "{name}: marked in the well");
            assert!(palette.text_selection.alpha >= 0.1, "{name}: a selection shows, {}", palette.text_selection.alpha);
            assert!(least(palette.text_primary, &[tint, palette.surface_control, palette.text_selection]) >= 4.5, "{name}: selected");
            for shares in [panel.calls.error, panel.calls.attention, panel.calls.paused] {
                assert!(shares.plate >= 0.08, "{name}: a call shows, {shares:?}");
                assert!(least(raised.text_primary, &[tint, shares.colour.with_alpha(shares.plate)]) >= 4.5, "{name}: {shares:?}");
            }
            let attention = panel.calls.attention;
            assert!(least(raised.accent, &[tint, attention.colour.with_alpha(attention.plate)]) >= 4.5, "{name}: the call's own words");
            assert!(contrast_ratio(Rgb8::from_color(palette.on_accent), Rgb8::from_color(palette.accent)) >= 4.5, "{name}: a tick");
            for fill in [palette.accent_hover, palette.accent_pressed] {
                assert!(contrast_ratio(Rgb8::from_color(palette.on_accent), Rgb8::from_color(fill)) >= 4.5, "{name}: a button held, {fill:?}");
            }
        }
    }

    #[test]
    fn a_panel_is_let_through_and_what_stands_on_an_opaque_ground_is_not() {
        for (name, panel) in every() {
            assert!((0.8..0.95).contains(&panel.palette.surface_raised.alpha), "{name}");
            assert_eq!(panel.opaque.surface_raised.alpha, 1.0, "{name}");
            assert_eq!(panel.palette.surface_base, panel.opaque.surface_base, "{name}: an opaque ground stays one");
            assert!(panel.palette.surface_control.alpha >= 0.04, "{name}: the mark shows");
        }
    }
}
