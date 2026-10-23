//! The logo on the Start button, in its own colours, able to carry one state
//! of the machine, by priority: with no internet the corridor bar breaks at
//! the brackets' centre gap, on energy saver the brackets calm to the
//! secondary text colour, during Focus the bar drains, lit only for the time
//! left, and in Quiet mode it goes quiet in the tertiary text colour. A new
//! state swaps the drawing; nothing moves. The logo's box snaps to device
//! pixels, so the cuts a state makes in the bar fall on whole pixels. It never
//! rotates or mirrors, whatever edge the bar sits on.

// -- Crate Imports --
use super::logo::{BAR, BAR_COLOUR, BRACKETS, BRACKETS_COLOUR, CANVAS, CENTRE_GAP, logo_outline};
use crate::render::theme::Palette;
use crate::render::{
    Color, DpiScale, Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape,
};
use crate::ui::status::NetworkShown;

/// The logo's square box on the Start button.
const LOGO_SIDE: f32 = 24.0;
/// The room the logo takes along the button, which content after it clears.
const SLOT_WIDTH: f32 = 28.0;
/// The steps a focus session's bar drains in.
pub const FOCUS_STEPS: u8 = 28;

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

/// The logo's box for a logo centred on `center`, on whole device pixels.
fn logo_box(center: LogicalPoint, scale: DpiScale) -> LogicalRect {
    let side = scale.snap(LOGO_SIDE);
    let left = scale.snap(center.x - side / 2.0);
    let top = scale.snap(center.y - side / 2.0);
    LogicalRect {
        left,
        top,
        right: left + side,
        bottom: top + side,
    }
}

/// The hexagon the logo's brackets trace, for a logo centred on `center`:
/// what the console glow follows.
fn start_logo_outline(center: LogicalPoint, scale: DpiScale) -> Shape {
    logo_outline(logo_box(center, scale))
}

/// The console glow behind the logos centred on `centers`, following the
/// hexagon their brackets trace, in the brackets' own colour at the theme's
/// glow strength: the bar's, and its crop in Settings, under its clips.
pub(in crate::ui) fn draw_start_logo_glow(
    context: &mut RenderContext<'_>,
    centers: &[LogicalPoint],
    palette: &Palette,
) -> Result<(), RenderError> {
    let scale = context.dpi_scale();
    let outlines: Vec<Shape> = centers.iter().map(|center| start_logo_outline(*center, scale)).collect();
    let color = BRACKETS_COLOUR.with_alpha(palette.accent_glow.alpha);
    for blur in [6.0, 3.0] {
        let offset = LogicalPoint { x: 0.0, y: 0.0 };
        context.draw_shadow_in_clips(&outlines, Shadow { offset, blur, color })?;
    }
    Ok(())
}

/// The bar's pieces across `bounds`, the logo's box: whole, or, with no
/// internet, two equal halves around a centred break in whole device pixels,
/// never narrower than the brackets' centre gap, so it reads as a break and
/// not a seam.
fn bar_pieces(bounds: LogicalRect, state: LogoState, pixel: f32) -> Vec<(f32, f32)> {
    if state != LogoState::Offline {
        return vec![(bounds.left, bounds.right)];
    }
    let pixels = (bounds.width() / pixel).round();
    let exact = bounds.width() * (CENTRE_GAP.1 - CENTRE_GAP.0) / CANVAS / pixel;
    let mut gap = (exact - 1e-3).ceil().max(1.0);
    // The halves are equal only when what is left splits evenly.
    if (pixels - gap) % 2.0 != 0.0 {
        gap += 1.0;
    }
    let half = (pixels - gap) / 2.0 * pixel;
    vec![(bounds.left, bounds.left + half), (bounds.right - half, bounds.right)]
}

/// The bar from `left` to `right` in `colour`, for a logo in `bounds`.
fn draw_bar_span(
    context: &mut RenderContext<'_>,
    bounds: LogicalRect,
    (left, right): (f32, f32),
    colour: Color,
) -> Result<(), RenderError> {
    if right <= left {
        return Ok(());
    }
    let span = LogicalRect { left, right, ..bounds };
    context.with_clip(span, |context| context.fill_glyph(&BAR, bounds, colour))
}

/// Draw the logo centred on `center`, washed in the open accent when Start
/// is `open`, carrying `state`.
pub(in crate::ui) fn draw_start_logo(
    context: &mut RenderContext<'_>,
    center: LogicalPoint,
    (open, state): (bool, LogoState),
    palette: &Palette,
) -> Result<(), RenderError> {
    let scale = context.dpi_scale();
    let bounds = logo_box(center, scale);
    if open {
        context.fill_shape(&logo_outline(bounds), Fill::Solid(palette.accent_open))?;
    }
    let brackets = if state == LogoState::Saver { palette.text_secondary } else { BRACKETS_COLOUR };
    context.fill_glyph(&BRACKETS, bounds, brackets)?;
    match state {
        LogoState::Focus { lit } => {
            let pixel = scale.device_pixel();
            let lit_width = bounds.width() * f32::from(lit) / f32::from(FOCUS_STEPS);
            let lit_right = bounds.left + (lit_width / pixel).round() * pixel;
            draw_bar_span(context, bounds, (bounds.left, lit_right), BAR_COLOUR)?;
            draw_bar_span(context, bounds, (lit_right, bounds.right), palette.stroke_subtle)
        }
        LogoState::Quiet => context.fill_glyph(&BAR, bounds, palette.text_tertiary),
        LogoState::Offline => {
            for piece in bar_pieces(bounds, state, scale.device_pixel()) {
                draw_bar_span(context, bounds, piece, BAR_COLOUR)?;
            }
            Ok(())
        }
        LogoState::Rest | LogoState::Saver => context.fill_glyph(&BAR, bounds, BAR_COLOUR),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FOCUS_STEPS, LOGO_SIDE, LogoState, bar_pieces, logo_box};
    use crate::render::{DpiScale, LogicalPoint, LogicalRect};
    use crate::ui::glyphs::logo::{CANVAS, CENTRE_GAP};
    use crate::ui::status::{LinkShown, NetworkShown};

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
    fn the_box_lands_on_whole_pixels_at_every_scale() {
        let center = LogicalPoint { x: 31.3, y: 23.7 };
        for dpi in [96, 120, 144, 168, 192] {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let bounds = logo_box(center, scale);
            for edge in [bounds.left, bounds.top, bounds.right, bounds.bottom] {
                let pixels = edge / scale.device_pixel();
                assert!((pixels - pixels.round()).abs() < 1e-3, "{edge} at {dpi}");
            }
            assert!((bounds.width() - LOGO_SIDE).abs() <= scale.device_pixel(), "{} at {dpi}", bounds.width());
            assert!((bounds.left + bounds.width() / 2.0 - center.x).abs() <= scale.device_pixel(), "centred at {dpi}");
        }
    }

    #[test]
    fn the_break_spans_the_centre_gap_with_equal_whole_pixel_halves_at_every_scale() {
        let bounds = |side: f32| LogicalRect { left: 10.0, top: 0.0, right: 10.0 + side, bottom: side };
        assert_eq!(bar_pieces(bounds(24.0), LogoState::Rest, 1.0), [(10.0, 34.0)]);
        assert_eq!(bar_pieces(bounds(24.0), LogoState::Saver, 0.5), [(10.0, 34.0)]);
        for pixel in [1.0_f32, 0.8, 1.0 / 1.5, 1.0 / 1.75, 0.5] {
            let side = (LOGO_SIDE / pixel).round() * pixel;
            let pieces = bar_pieces(bounds(side), LogoState::Offline, pixel);
            let [(first_left, first_right), (second_left, second_right)] = pieces[..] else {
                panic!("two halves at {pixel}");
            };
            let (first, second) = (first_right - first_left, second_right - second_left);
            assert!((first - second).abs() < 1e-4, "equal halves at {pixel}");
            assert!(((first / pixel) - (first / pixel).round()).abs() < 1e-3, "whole pixels at {pixel}");
            let gap = second_left - first_right;
            let centre_gap = side * (CENTRE_GAP.1 - CENTRE_GAP.0) / CANVAS;
            let spans_the_gap = gap >= centre_gap - 1e-3 && gap < centre_gap + 2.0 * pixel;
            assert!(spans_the_gap, "{gap} against {centre_gap} at {pixel}");
            assert!((first_left - 10.0 + second_right - 10.0 - side).abs() < 1e-4, "centred at {pixel}");
        }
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
