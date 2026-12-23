//! The logo on the Start button, in the palette's logo inks, able to carry one state
//! of the machine, by priority: with no internet the corridor bar breaks on
//! the brackets' own centre gap, on energy saver the brackets calm to the
//! secondary text colour, during Focus the bar drains, lit only for the time
//! left, and in Quiet mode it goes quiet in the tertiary text colour. The
//! logo is its box's hinted row, so every state is an ink or a clip on whole
//! pixels, and the open wash and the console glow follow the row's hexagon.
//! A new state swaps the drawing; nothing moves. It never rotates or mirrors,
//! whatever edge the bar sits on.

// -- Crate Imports --
use super::logo_rows::{LogoLayout, RowFit, logo_layout};
use crate::render::theme::Palette;
use crate::render::{Color, Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape};
use crate::ui::status::NetworkShown;

/// The logo's square box on the Start button.
pub(in crate::ui) const LOGO_SIDE: f32 = 24.0;
/// The room the logo takes along the button, which content after it clears.
const SLOT_WIDTH: f32 = 28.0;
/// The steps a focus session's bar drains in.
pub const FOCUS_STEPS: u8 = 28;
/// The console glow's strength over the brackets' colour.
const GLOW_ALPHA: f32 = 0.35;

/// The state of the machine the logo carries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogoState {
    #[default]
    Rest,
    /// Windows finds no internet: the bar breaks.
    Offline,
    /// Energy saver is on: the brackets calm.
    Saver,
    /// A focus session runs: the bar is lit for `lit` of `FOCUS_STEPS`.
    Focus { lit: u8 },
    /// Quiet mode is on: the bar goes quiet.
    Quiet,
}

impl LogoState {
    /// The state to carry: none when the person turned the living logo off,
    /// else no internet first, then energy saver, then `calm`, Focus's or
    /// Quiet mode's. A network not read yet says nothing.
    pub fn of(network: &NetworkShown, energy_saver: bool, living: bool, calm: LogoState) -> LogoState {
        match (living, network.offline(), energy_saver) {
            (false, ..) => LogoState::Rest,
            (true, true, _) => LogoState::Offline,
            (true, false, true) => LogoState::Saver,
            (true, false, false) => calm,
        }
    }

    /// Focus's state with `left` of `total` seconds to go: the steps still
    /// lit, rounded up, so the bar is whole at the start and empty only at
    /// the end.
    pub fn focus(left: i64, total: i64) -> LogoState {
        let steps = i64::from(FOCUS_STEPS);
        let lit = if total <= 0 { 0 } else { (left.clamp(0, total) * steps + total - 1) / total };
        LogoState::Focus { lit: lit as u8 }
    }

    /// Whether a console bar draws the glow behind the logo: never behind a
    /// custom picture, and never while energy saver calms it.
    pub(in crate::ui) fn glows(self, console: bool, custom_picture: bool) -> bool {
        console && !custom_picture && self != LogoState::Saver
    }
}

/// The room the logo takes along the Start button.
pub(in crate::ui) const fn logo_slot_width() -> f32 {
    SLOT_WIDTH
}

/// The console glow behind the logos centred on `centers`, following the
/// hexagon their brackets trace, in the palette's brackets ink: the bar's, and
/// its crop in Settings, under its clips.
pub(in crate::ui) fn draw_start_logo_glow(
    context: &mut RenderContext<'_>,
    centers: &[LogicalPoint],
    palette: &Palette,
) -> Result<(), RenderError> {
    let scale = context.dpi_scale();
    let outlines: Vec<Shape> = centers.iter().map(|center| logo_layout(*center, LOGO_SIDE, scale, RowFit::Nearest).outline).collect();
    let color = palette.logo.brackets.with_alpha(GLOW_ALPHA);
    for blur in [6.0, 3.0] {
        let offset = LogicalPoint { x: 0.0, y: 0.0 };
        context.draw_shadow_in_clips(&outlines, Shadow { offset, blur, color })?;
    }
    Ok(())
}

/// The bar's spans across the logo's box, each with its ink, for `state`:
/// whole; broken on the brackets' centre gap with no internet; or during
/// Focus lit from the left in whole device pixels, the rest unlit.
fn bar_spans(layout: &LogoLayout, state: LogoState, pixel: f32, palette: &Palette) -> Vec<((f32, f32), Color)> {
    let (left, right) = (layout.bounds.left, layout.bounds.right);
    let bar = palette.logo.bar;
    match state {
        LogoState::Offline => vec![((left, layout.gap.0), bar), ((layout.gap.1, right), bar)],
        LogoState::Focus { lit } => {
            // Counted in whole pixels, a half rounding up, so the lit columns
            // never hang on where the button sits.
            let steps = u32::from(FOCUS_STEPS);
            let lit_pixels = (layout.pixels * u32::from(lit) + steps / 2) / steps;
            let lit_right = left + lit_pixels as f32 * pixel;
            vec![((left, lit_right), bar), ((lit_right, right), palette.stroke_subtle)]
        }
        LogoState::Quiet => vec![((left, right), palette.text_tertiary)],
        LogoState::Rest | LogoState::Saver => vec![((left, right), bar)],
    }
}

/// Draw the logo centred on `center` in a box `side` long, washed in the open
/// accent when Start is `open`, carrying `state`.
pub(in crate::ui) fn draw_start_logo(
    context: &mut RenderContext<'_>,
    (center, side): (LogicalPoint, f32),
    (open, state): (bool, LogoState),
    palette: &Palette,
) -> Result<(), RenderError> {
    let scale = context.dpi_scale();
    let layout = logo_layout(center, side, scale, RowFit::Nearest);
    if open {
        context.fill_shape(&layout.outline, Fill::Solid(palette.accent_open))?;
    }
    let brackets = if state == LogoState::Saver { palette.text_secondary } else { palette.logo.brackets };
    context.fill_glyph(&layout.brackets, layout.bounds, brackets)?;
    for ((left, right), colour) in bar_spans(&layout, state, scale.device_pixel(), palette) {
        if right <= left {
            continue;
        }
        let span = LogicalRect { left, right, ..layout.bounds };
        context.with_clip(span, |context| context.fill_glyph(&layout.bar, layout.bounds, colour))?;
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FOCUS_STEPS, GLOW_ALPHA, LOGO_SIDE, LogoState, bar_spans, draw_start_logo, draw_start_logo_glow};
    use crate::render::theme::{AccentChoice, AccentPreset, Palette, ThemeChoice};
    use crate::render::{Color, DpiScale, GlyphStep, LogicalPoint, LogicalRect, RenderDevice, Shape};
    use crate::ui::glyphs::logo_rows::{RowFit, logo_layout};
    use crate::ui::status::{LinkShown, NetworkShown};

    /// The scales the bar is checked at, 100 to 250 percent.
    const DPIS: [u32; 7] = [96, 120, 144, 168, 192, 216, 240];

    fn whole(value: f32, pixel: f32) -> bool {
        ((value / pixel) - (value / pixel).round()).abs() < 1e-3
    }

    /// The logo drawn alone in `state` at `dpi`, centred in a 48 DIP square:
    /// each pixel's straight colour and alpha, by row and column from the
    /// logo's own corner, and its side in pixels.
    fn drawn_alone(device: &RenderDevice, dpi: u32, state: LogoState) -> (impl Fn(usize, usize) -> [u8; 4], usize) {
        let scale = DpiScale::from_dots_per_inch(dpi);
        let pixel = scale.device_pixel();
        let center = LogicalPoint { x: 24.0, y: 24.0 };
        let square = scale.logical_to_physical(48.0) as u32;
        let palette = Palette::CORRIDOR;
        let drawn = device
            .draw_pixels(square, dpi, |context| draw_start_logo(context, (center, LOGO_SIDE), (false, state), &palette))
            .expect("drawn");
        let bounds = logo_layout(center, LOGO_SIDE, scale, RowFit::Nearest).bounds;
        let (left, top) = ((bounds.left / pixel).round() as usize, (bounds.top / pixel).round() as usize);
        let bytes = drawn.bytes().to_vec();
        let at = move |column: usize, row: usize| {
            let index = ((top + row) * square as usize + left + column) * 4;
            [bytes[index + 2], bytes[index + 1], bytes[index], bytes[index + 3]]
        };
        (at, (bounds.width() / pixel).round() as usize)
    }

    #[test]
    fn the_logo_carries_no_internet_first_then_energy_saver_and_nothing_when_off() {
        let online = NetworkShown::Connected { link: LinkShown::Wireless, internet: true, name: None };
        let limited = NetworkShown::Connected { link: LinkShown::Wired, internet: false, name: None };
        let rest = LogoState::Rest;
        assert_eq!(LogoState::of(&online, false, true, rest), LogoState::Rest);
        assert_eq!(LogoState::of(&online, true, true, rest), LogoState::Saver);
        assert_eq!(LogoState::of(&limited, false, true, rest), LogoState::Offline);
        assert_eq!(LogoState::of(&limited, true, true, rest), LogoState::Offline, "no internet comes first");
        assert_eq!(LogoState::of(&NetworkShown::NotConnected, true, true, rest), LogoState::Offline);
        assert_eq!(LogoState::of(&NetworkShown::Unknown, false, true, rest), LogoState::Rest, "not read says nothing");
        assert_eq!(LogoState::of(&NetworkShown::Unknown, true, true, rest), LogoState::Saver);
        for network in [online.clone(), limited.clone(), NetworkShown::NotConnected] {
            let off = LogoState::of(&network, true, false, LogoState::Quiet);
            assert_eq!(off, LogoState::Rest, "the switch turns it off");
        }
        assert_eq!(LogoState::of(&online, false, true, LogoState::Quiet), LogoState::Quiet, "quiet comes last");
        assert_eq!(LogoState::of(&online, true, true, LogoState::Quiet), LogoState::Saver);
        assert_eq!(LogoState::of(&limited, false, true, LogoState::Focus { lit: 3 }), LogoState::Offline);
        assert_eq!(LogoState::of(&online, false, true, LogoState::Focus { lit: 3 }), LogoState::Focus { lit: 3 });
    }

    #[test]
    fn the_console_glow_goes_under_energy_saver_and_behind_a_picture() {
        assert!(LogoState::Rest.glows(true, false) && LogoState::Offline.glows(true, false));
        assert!(!LogoState::Saver.glows(true, false), "energy saver calms the glow");
        assert!(!LogoState::Rest.glows(true, true), "a custom picture has none");
        assert!(!LogoState::Rest.glows(false, false), "only a console bar glows");
    }

    #[test]
    fn the_box_is_the_row_for_its_pixels_on_whole_pixels_at_every_scale() {
        let center = LogicalPoint { x: 31.3, y: 23.7 };
        for (dpi, side) in DPIS.into_iter().zip([24, 30, 36, 42, 48, 48, 60]) {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let pixel = scale.device_pixel();
            let bounds = logo_layout(center, LOGO_SIDE, scale, RowFit::Nearest).bounds;
            assert!(((bounds.width() / pixel) - side as f32).abs() < 1e-3, "{} at {dpi}", bounds.width());
            for edge in [bounds.left, bounds.top, bounds.right, bounds.bottom] {
                assert!(whole(edge, pixel), "{edge} at {dpi}");
            }
            assert!((bounds.left + bounds.width() / 2.0 - center.x).abs() <= pixel / 2.0 + 1e-4, "centred at {dpi}");
        }
    }

    #[test]
    fn the_break_is_the_brackets_own_centre_gap_at_every_scale() {
        let palette = Palette::CORRIDOR;
        let center = LogicalPoint { x: 40.0, y: 30.0 };
        // Up to 250 percent the rows, at 400 the vector logo.
        for dpi in DPIS.into_iter().chain([384]) {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let layout = logo_layout(center, LOGO_SIDE, scale, RowFit::Nearest);
            let (left, right) = (layout.bounds.left, layout.bounds.right);
            let whole_bar = bar_spans(&layout, LogoState::Rest, scale.device_pixel(), &palette);
            assert_eq!(whole_bar, [((left, right), palette.logo.bar)]);
            let spans = bar_spans(&layout, LogoState::Offline, scale.device_pixel(), &palette);
            let [((first_left, first_right), _), ((second_left, second_right), _)] = spans[..] else {
                panic!("two pieces at {dpi}");
            };
            assert_eq!((first_left, second_right), (left, right), "the bar runs on to its ends at {dpi}");
            // The brackets' innermost corners, either side of the middle.
            let unit = layout.bounds.width() / layout.brackets.canvas;
            let middle = layout.brackets.canvas / 2.0;
            let across: Vec<f32> = layout
                .brackets
                .steps
                .iter()
                .filter_map(|step| match *step {
                    GlyphStep::Move(x, _) | GlyphStep::Line(x, _) => Some(x),
                    _ => None,
                })
                .collect();
            let inner_left = across.iter().copied().filter(|x| *x < middle).fold(0.0, f32::max);
            let inner_right = across.iter().copied().filter(|x| *x > middle).fold(f32::MAX, f32::min);
            assert!((first_right - (left + inner_left * unit)).abs() < 1e-3, "the left piece ends with the brackets at {dpi}");
            assert!((second_left - (left + inner_right * unit)).abs() < 1e-3, "the right one starts with them at {dpi}");
            if dpi <= 240 {
                let pixel = scale.device_pixel();
                assert!(whole(first_right, pixel) && whole(second_left, pixel), "on whole pixels at {dpi}");
                assert!(second_left - first_right >= 2.0 * pixel - 1e-3, "two pixels or more at {dpi}");
            }
        }
    }

    #[test]
    fn focus_lights_whole_pixel_columns_from_the_left() {
        let palette = Palette::CORRIDOR;
        let scale = DpiScale::from_dots_per_inch(96);
        let layout = logo_layout(LogicalPoint { x: 20.0, y: 20.0 }, LOGO_SIDE, scale, RowFit::Nearest);
        let left = layout.bounds.left;
        let spans = bar_spans(&layout, LogoState::Focus { lit: 17 }, 1.0, &palette);
        assert_eq!(spans, [((left, left + 15.0), palette.logo.bar),((left + 15.0, left + 24.0), palette.stroke_subtle)]);
        for dpi in DPIS {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let pixel = scale.device_pixel();
            for lit in 0..=FOCUS_STEPS {
                // The row's pixels times the share lit, a half rounding up.
                let side = logo_layout(LogicalPoint { x: 20.0, y: 20.0 }, LOGO_SIDE, scale, RowFit::Nearest).pixels;
                let wanted = (f64::from(side) * f64::from(lit) / f64::from(FOCUS_STEPS) + 0.5).floor() as u32;
                // The same count wherever the button sits along the bar.
                for x in [20.0, 20.3, 31.7, 100.1, 577.9, 1903.45] {
                    let layout = logo_layout(LogicalPoint { x, y: 20.0 }, LOGO_SIDE, scale, RowFit::Nearest);
                    let spans = bar_spans(&layout, LogoState::Focus { lit }, pixel, &palette);
                    let lit_right = spans[0].0.1;
                    assert!(whole(lit_right, pixel), "{lit} at {dpi}, x {x}");
                    let columns = ((lit_right - layout.bounds.left) / pixel).round() as u32;
                    assert_eq!(columns, wanted, "{lit} of {} at {dpi}, x {x}", layout.pixels);
                }
            }
        }
    }

    #[test]
    fn drawn_offline_the_break_is_the_brackets_gap_column_for_column() {
        let device = RenderDevice::new().expect("a render device");
        for dpi in [96, 120, 144, 168] {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let pixel = scale.device_pixel();
            let layout = logo_layout(LogicalPoint { x: 24.0, y: 24.0 }, LOGO_SIDE, scale, RowFit::Nearest);
            let Shape::Hexagon { bounds: hexagon, point_depth, .. } = layout.outline else {
                panic!("a hexagon");
            };
            let margin = ((hexagon.top - layout.bounds.top) / pixel).round() as usize;
            let corner = (point_depth / pixel).round() as usize;
            let (at, side) = drawn_alone(&device, dpi, LogoState::Offline);
            let gap: Vec<usize> = (corner + 1..side - corner).filter(|column| at(*column, margin)[3] == 0).collect();
            let broken: Vec<usize> = (0..side).filter(|column| at(*column, side / 2)[3] == 0).collect();
            assert!(gap.len() >= 2, "a real gap at {dpi}: {gap:?}");
            assert_eq!(broken, gap, "at {dpi}");
        }
    }

    #[test]
    fn drawn_at_rest_every_opaque_pixel_is_one_of_the_two_oranges() {
        let device = RenderDevice::new().expect("a render device");
        let rgb = |colour: Color| [colour.red, colour.green, colour.blue].map(|channel| (channel * 255.0).round() as u8);
        let logo = Palette::CORRIDOR.logo;
        let inks = [rgb(logo.brackets), rgb(logo.bar)];
        for (dpi, wanted) in [(96, 24), (120, 30), (144, 36), (168, 42)] {
            let (at, side) = drawn_alone(&device, dpi, LogoState::Rest);
            assert_eq!(side, wanted, "the row at {dpi}");
            let opaque: Vec<[u8; 4]> = (0..side)
                .flat_map(|row| (0..side).map(move |column| (column, row)))
                .map(|(column, row)| at(column, row))
                .filter(|pixel| pixel[3] == 255)
                .collect();
            assert!(opaque.len() > side * side / 8, "the logo is drawn at {dpi}");
            for pixel in opaque {
                assert!(inks.contains(&[pixel[0], pixel[1], pixel[2]]), "{pixel:?} at {dpi}");
            }
        }
    }

    #[test]
    fn the_console_glow_is_the_brackets_orange_at_the_glow_strength() {
        let brackets = Palette::CORRIDOR.logo.brackets;
        assert_eq!(brackets.with_alpha(GLOW_ALPHA), Color::from_rgb8(0xDD, 0x6B, 0x0D).with_alpha(0.35));
    }

    #[test]
    fn a_derived_palette_draws_its_own_brackets_and_bar_and_glows_in_its_brackets() {
        let device = RenderDevice::new().expect("a render device");
        let palette = Palette::resolve(&ThemeChoice::with_accent(AccentChoice::Preset(AccentPreset::Verdant))).0;
        assert_ne!(palette.logo, Palette::CORRIDOR.logo, "a derived accent re-inks the logo");
        let rgb = |colour: Color| [colour.red, colour.green, colour.blue].map(|channel| (channel * 255.0).round() as u8);
        let inks = [rgb(palette.logo.brackets), rgb(palette.logo.bar)];
        let center = LogicalPoint { x: 24.0, y: 24.0 };
        let drawn = device.draw_pixels(48, 96, |context| draw_start_logo(context, (center, LOGO_SIDE), (false, LogoState::Rest), &palette)).expect("drawn");
        let opaque: Vec<[u8; 3]> = drawn.bytes().chunks(4).filter(|p| p[3] == 255).map(|p| [p[2], p[1], p[0]]).collect();
        assert!(!opaque.is_empty());
        assert!(opaque.iter().all(|pixel| inks.contains(pixel)), "only the derived inks are drawn");
        assert!(opaque.iter().any(|pixel| *pixel == inks[0]) && opaque.iter().any(|pixel| *pixel == inks[1]));

        let whole = LogicalRect { left: 0.0, top: 0.0, right: 48.0, bottom: 48.0 };
        let glow_of = |palette: &Palette| {
            device
                .draw_pixels(48, 96, |context| {
                    context.with_clip(whole, |context| draw_start_logo_glow(context, &[center], palette))
                })
                .expect("drawn")
                .bytes()
                .to_vec()
        };
        let (ours, brand) = (glow_of(&palette), glow_of(&Palette::CORRIDOR));
        assert!(ours.chunks(4).any(|pixel| pixel[3] > 0), "the glow draws");
        assert_ne!(ours, brand, "the glow follows the palette's brackets");
    }

    #[test]
    fn a_focus_bar_drains_in_whole_steps_and_empties_only_at_the_end() {
        assert_eq!(LogoState::focus(1500, 1500), LogoState::Focus { lit: FOCUS_STEPS });
        assert_eq!(LogoState::focus(1, 1500), LogoState::Focus { lit: 1 }, "a second left still lights a step");
        assert_eq!(LogoState::focus(0, 1500), LogoState::Focus { lit: 0 });
        assert_eq!(LogoState::focus(750, 1500), LogoState::Focus { lit: 14 });
        assert_eq!(LogoState::focus(-5, 1500), LogoState::Focus { lit: 0 });
        assert_eq!(LogoState::focus(9000, 1500), LogoState::Focus { lit: FOCUS_STEPS });
        assert_eq!(LogoState::focus(10, 0), LogoState::Focus { lit: 0 });
    }
}
