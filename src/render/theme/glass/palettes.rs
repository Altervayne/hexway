//! The palettes of a material: the bar's, which stands on the bar's own tint
//! and ink, and the one every other surface takes. Both are built on the
//! opaque colours that stand in for tint and blur, and their inks, accent and
//! status colours are the ones that also hold on the tint over anything.

// -- Crate Imports --
use super::super::color_math::Rgb8;
use super::super::derive::{AccentChoice, drawn_accent, palette_on};
use super::super::ground::Ground;
use super::super::guards::{AccentRefusalKind, drawn_accent_verdict};
use super::super::logo_inks::LogoInks;
use super::super::palette::{HOVER_VEIL_ON_PLATE, HOVER_VEIL_ON_SURFACE, Palette, SCRIM_ALPHA};
use super::super::presets::AccentPreset;
use super::super::surfaces::critical_on;
use super::colour::{BLACK, Levels, WHITE, contrast, levels, luminance, nudged, over, rounded};
use super::solved::{Last, glass_tints, place};
use super::solver::{GlassMaterial, GlassSurface, GlassTints, MARK, ON_PLATE, TILE, worst_kept};
use super::written::{held_fill, written_inks};
use crate::render::color::Color;

/// How far a dark panel's base is deeper than the panel, and a light one's.
const DARK_BASE: f64 = 0.2;
const LIGHT_BASE: f64 = 0.04;

/// How much ink each opaque role carries over the ground.
const PRESSED: f64 = 0.12;
const TILE_PRESSED: f64 = 0.10;
const HAIRLINE: f64 = 0.14;
const STRONG_LINE: f64 = 0.30;
const TRACK: f64 = 0.10;
const FILL: f64 = 0.60;
const DISABLED: f64 = 0.42;

/// How far an island's gradient runs either side of its ground.
const GRADIENT: f64 = 0.02;

/// The least contrast of the logo's inks on the opaque ground.
const LOGO: f64 = 3.0;

/// The palettes one material draws with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassPalettes {
    /// The bar and the dock.
    pub bar: Palette,
    /// Start, menus, panels, windows and everything else.
    pub panel: Palette,
}

/// The palettes of `material` on `ground`. The person's accent stays; on the
/// lens, whose colour is the accent, the bar marks in its ink and the panels
/// in the lens's colour, moved until it reads. The logo follows the person's
/// accent everywhere.
pub fn glass_palettes(material: GlassMaterial, ground: Ground, accent: AccentChoice) -> GlassPalettes {
    static KEPT: [Last<(GlassMaterial, AccentChoice), GlassPalettes>; 6] = [const { Last::new() }; 6];
    KEPT[place(material, ground)].of((material, accent), || worked_out(material, ground, accent))
}

fn worked_out(material: GlassMaterial, ground: Ground, accent: AccentChoice) -> GlassPalettes {
    let tints = glass_tints(material, ground);
    let (bar, panel) = match material {
        GlassMaterial::Lens(_) => (AccentChoice::Custom(tints.bar.ink), AccentChoice::Custom(tints.bar.tint)),
        GlassMaterial::Frosted | GlassMaterial::Smoked => (accent, accent),
    };
    // The lens's ink, and not the mode, says which way its bar runs.
    let bar_ground = if runs_dark(&tints.bar) { Ground::Dark } else { Ground::Light };
    GlassPalettes {
        bar: palette(&tints.bar, levels(tints.bar.solid), bar_ground, (bar, accent)),
        panel: palette(&tints.panel, panel_base(&tints.panel, ground), ground, (panel, accent)),
    }
}

/// Whether `accent` is kept on `material`, judged as the bar and the panels
/// draw it. The lens shows it in the logo alone, held readable there, so any
/// is kept.
pub fn glass_accent_verdict(material: GlassMaterial, ground: Ground, accent: AccentChoice) -> Result<(), AccentRefusalKind> {
    if matches!(material, GlassMaterial::Lens(_)) {
        return Ok(());
    }
    // The accent rules read no logo and no wash, and a slider asks often.
    let GlassTints { bar, panel, .. } = glass_tints(material, ground);
    let bar_ground = if runs_dark(&bar) { Ground::Dark } else { Ground::Light };
    drawn_accent_verdict(&marked(&panel, panel_base(&panel, ground), ground, accent))
        .and_then(|()| drawn_accent_verdict(&marked(&bar, levels(bar.solid), bar_ground, accent)))
}

/// `accent` as the panels of `material` draw it.
pub fn glass_accent(material: GlassMaterial, ground: Ground, accent: AccentChoice) -> Rgb8 {
    let panel = glass_tints(material, ground).panel;
    Rgb8::from_color(marked(&panel, panel_base(&panel, ground), ground, accent).accent)
}

/// The ground under a panel's cards: a step deeper than the panel.
fn panel_base(panel: &GlassSurface, ground: Ground) -> Levels {
    match ground {
        Ground::Dark => over(BLACK, DARK_BASE, levels(panel.solid)),
        Ground::Light => over(levels(panel.ink), LIGHT_BASE, levels(panel.solid)),
    }
}

/// The surfaces, the text, the accent and the alert of `surface`: all the
/// accent's rules read.
fn marked(surface: &GlassSurface, base: Levels, ground: Ground, accent: AccentChoice) -> Palette {
    let accent = readable_accent(surface, ground, accent);
    let drawn = palette_on(standing_on(surface, base, ground), ground, accent);
    Palette { status_critical: legible_status(drawn.status_critical, surface), ..drawn }
}

fn legible_status(colour: Color, surface: &GlassSurface) -> Color {
    legible(Rgb8::from_color(colour), surface, ON_PLATE).to_color()
}

fn palette(surface: &GlassSurface, base: Levels, ground: Ground, (accent, logo): (AccentChoice, AccentChoice)) -> Palette {
    let drawn = marked(surface, base, ground, accent);
    let held = |fill: Color| held_fill(fill, drawn.accent, drawn.on_accent);
    Palette {
        accent_hover: held(drawn.accent_hover),
        accent_pressed: held(drawn.accent_pressed),
        accent_open: open_wash(&drawn),
        status_paused: legible_status(drawn.status_paused, surface),
        logo: logo_inks(logo, ground, surface),
        written: written_inks(&drawn, surface),
        ..drawn
    }
}

/// The accent's wash behind a button that calls or is open, as strong as the
/// text over it allows: a lens marks in its ink, so its wash darkens or
/// lightens the bar toward its own text.
fn open_wash(palette: &Palette) -> Color {
    let of = |color: Color| levels(Rgb8::from_color(color));
    let inks = [palette.text_primary, palette.text_secondary].map(of);
    let grounds = [palette.surface_base, palette.raised_top, palette.raised_bottom].map(of);
    let reads = |share: f32| {
        let washed = grounds.map(|ground| levels(rounded(over(of(palette.accent), f64::from(share), ground))));
        washed.iter().all(|ground| inks.iter().all(|ink| contrast(*ink, *ground) >= ON_PLATE))
    };
    let full = (palette.accent_open.alpha * 100.0).round() as u8;
    let share = (0..=full).rev().map(|percent| f32::from(percent) / 100.0).find(|share| reads(*share));
    palette.accent_open.with_alpha(share.unwrap_or(0.0))
}

/// The surfaces and the text of `surface`, `base` under them; the accent's
/// roles are still the ground's own.
fn standing_on(surface: &GlassSurface, base: Levels, ground: Ground) -> Palette {
    let (solid, ink) = (levels(surface.solid), levels(surface.ink));
    let shade = |colour: Levels| rounded(colour).to_color();
    let inked = |strength: f64| shade(over(ink, strength, solid));
    let (primary, second) = (surface.ink.to_color(), surface.second_ink.to_color());
    let tile = over(ink, TILE, solid);
    let own = ground.base();
    Palette {
        surface_base: shade(base),
        surface_raised: shade(solid),
        surface_control: shade(over(ink, f64::from(HOVER_VEIL_ON_SURFACE), base)),
        surface_pressed: shade(over(ink, PRESSED, base)),
        raised_top: shade(over(WHITE, GRADIENT, solid)),
        raised_bottom: shade(over(BLACK, GRADIENT, solid)),
        meter_track: inked(TRACK),
        meter_fill: inked(FILL),
        stroke_subtle: inked(HAIRLINE),
        stroke_strong: inked(STRONG_LINE),
        text_primary: primary,
        // A third ink would fall under the contrast text keeps over anything.
        text_secondary: second,
        text_tertiary: second,
        text_disabled: inked(DISABLED),
        status_critical: critical_on(surface.solid, ground),
        texture_dot: primary.with_alpha(own.texture_dot.alpha),
        hide_tint: primary.with_alpha(own.hide_tint.alpha),
        plate_rest: shade(tile),
        plate_hover: shade(over(ink, f64::from(HOVER_VEIL_ON_PLATE), tile)),
        plate_pressed: inked(TILE_PRESSED),
        hover_veil: primary,
        scrim: shade(base).with_alpha(SCRIM_ALPHA),
        ..own
    }
}

/// The accent as chosen when it reads on `surface`, else its nearest shade
/// that does.
fn readable_accent(surface: &GlassSurface, ground: Ground, accent: AccentChoice) -> AccentChoice {
    let drawn = drawn_accent(accent, ground, surface.solid);
    let read = legible(drawn, surface, ON_PLATE);
    if read == drawn { accent } else { AccentChoice::Custom(read) }
}

/// `colour`, its lightness moved toward the ink until it reaches `ratio` on
/// the opaque ground and a mark's contrast on the tint over anything; the ink
/// itself when no shade of it does.
fn legible(colour: Rgb8, surface: &GlassSurface, ratio: f64) -> Rgb8 {
    let reads = |shade: Rgb8| {
        contrast(levels(shade), levels(surface.solid)) >= ratio && worst_kept(levels(shade), surface) >= MARK
    };
    shades(colour, surface).find(|shade| reads(*shade)).unwrap_or(surface.ink)
}

/// Whether `surface` is the dark of the two: its ink is lighter.
pub(super) fn runs_dark(surface: &GlassSurface) -> bool {
    luminance(levels(surface.ink)) > luminance(levels(surface.solid))
}

/// `colour` as it is, then its shades toward the ink of `surface`.
pub(super) fn shades(colour: Rgb8, surface: &GlassSurface) -> impl Iterator<Item = Rgb8> {
    shades_toward(colour, runs_dark(surface))
}

/// `colour` as it is, then its shades up in lightness, or down.
pub(super) fn shades_toward(colour: Rgb8, lighter: bool) -> impl Iterator<Item = Rgb8> {
    const FINEST: f64 = 0.01;
    let toward = if lighter { FINEST } else { -FINEST };
    std::iter::once(colour).chain((1..=100).map(move |step| rounded(nudged(levels(colour), toward * f64::from(step)))))
}

/// The logo's inks for `accent`, each moved until it reads on the opaque
/// ground.
fn logo_inks(accent: AccentChoice, ground: Ground, surface: &GlassSurface) -> LogoInks {
    let corridor = accent == AccentChoice::Preset(AccentPreset::Corridor);
    let inks = LogoInks::derive(accent.ramp().base, corridor, ground, surface.solid);
    let read = |ink: Color| {
        let reads = |shade: &Rgb8| contrast(levels(*shade), levels(surface.solid)) >= LOGO;
        shades(Rgb8::from_color(ink), surface).find(reads).unwrap_or(surface.ink).to_color()
    };
    LogoInks {
        brackets: read(inks.brackets),
        bar: read(inks.bar),
        motif: read(inks.motif),
        petal_near: read(inks.petal_near),
        petal_far: read(inks.petal_far),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AccentChoice, GlassMaterial, GlassPalettes, Ground, Rgb8, drawn_accent_verdict, glass_accent, glass_accent_verdict, glass_palettes};

    #[test]
    fn an_accent_is_judged_as_the_whole_palettes_would_judge_it() {
        let step = |index: u32| (index * 51) as u8;
        let (mut kept, mut refused) = (0, 0);
        for material in [GlassMaterial::Frosted, GlassMaterial::Smoked] {
            for ground in Ground::ALL {
                for index in 0..216 {
                    let accent = AccentChoice::Custom(Rgb8::new(step(index / 36), step(index / 6 % 6), step(index % 6)));
                    let GlassPalettes { bar, panel } = glass_palettes(material, ground, accent);
                    let whole = drawn_accent_verdict(&panel).and_then(|()| drawn_accent_verdict(&bar));
                    assert_eq!(glass_accent_verdict(material, ground, accent), whole, "{material:?} {ground:?} {accent:?}");
                    assert_eq!(glass_accent(material, ground, accent), Rgb8::from_color(panel.accent));
                    if whole.is_ok() { kept += 1 } else { refused += 1 }
                }
            }
        }
        assert!(kept > 0 && refused > 0, "{kept} kept, {refused} refused");
    }
}
