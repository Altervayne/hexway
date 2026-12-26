//! What a material's small surfaces write in a colour, and the fills under
//! what is written on the accent: each moved until it reads on every opaque
//! ground it meets there, and on a plate over any content of the screen.

// -- Crate Imports --
use super::super::color_math::Rgb8;
use super::super::palette::{PLATE_ALPHA, Palette};
use super::super::written_inks::WrittenInks;
use super::colour::{Levels, contrast, levels, over, rounded};
use super::palettes::shades;
use super::solver::{ANYTHING, GlassSurface, ON_PLATE};
use crate::render::color::Color;

fn of(colour: Color) -> Levels {
    levels(Rgb8::from_color(colour))
}

/// `colour` or its first shade toward the ink of `surface` that is read on
/// each of `grounds`; the ink when none is.
fn read_on(colour: Color, surface: &GlassSurface, grounds: &[Levels]) -> Color {
    let reads = |shade: &Rgb8| grounds.iter().all(|ground| contrast(levels(*shade), *ground) >= ON_PLATE);
    shades(Rgb8::from_color(colour), surface).find(reads).unwrap_or(surface.ink).to_color()
}

/// The inks `palette`, standing on `surface`, writes with.
pub(super) fn written_inks(palette: &Palette, surface: &GlassSurface) -> WrittenInks {
    let raised = [palette.surface_raised, palette.raised_top, palette.raised_bottom].map(of);
    let washed = raised.map(|ground| levels(rounded(over(of(palette.accent), f64::from(palette.accent_wash.alpha), ground))));
    let plates = ANYTHING.map(|under| levels(rounded(over(of(palette.surface_base), f64::from(PLATE_ALPHA), under))));
    let buttons = [palette.surface_control, palette.plate_hover, palette.surface_pressed].map(of);
    let critical = of(palette.status_critical);
    let [white, black] = [255, 0].map(|level| Color::from_rgb8(level, level, level));
    let on_critical = [palette.text_primary, palette.surface_base, white].into_iter().find(|ink| contrast(of(*ink), critical) >= ON_PLATE);
    WrittenInks {
        accent: read_on(palette.accent, surface, &[washed.as_slice(), &plates].concat()),
        critical: read_on(palette.status_critical, surface, &[raised, buttons].concat()),
        on_critical: on_critical.unwrap_or(black),
        recording_paused: read_on(palette.recording_paused, surface, &raised),
    }
}

/// An accent's `fill`, brought back toward `accent` until what is written on
/// it in `on_accent` reads.
pub(super) fn held_fill(fill: Color, accent: Color, on_accent: Color) -> Color {
    let back = |part: u8| rounded(over(of(accent), f64::from(part) / 20.0, of(fill)));
    let read = (0..=20).map(back).find(|shade| contrast(of(on_accent), levels(*shade)) >= ON_PLATE);
    read.map_or(accent, Rgb8::to_color)
}
