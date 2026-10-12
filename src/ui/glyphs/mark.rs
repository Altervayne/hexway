//! The Hexway mark: a flat-top hexagon with the corridor line through it, in a
//! 28 x 24 box. The line is one device pixel heavier than the hexagon's
//! outline and is the bar's one orange stroke at rest. The mark never rotates
//! or mirrors, whatever edge the bar sits on. It can carry one state of the
//! machine, by priority: with no internet the line breaks at its centre, on
//! energy saver the hexagon calms to a secondary outline, during Focus the
//! line drains, lit only for the time left, and in Quiet mode it goes quiet
//! in the tertiary text colour. A new state swaps the drawing; nothing
//! moves.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape, ShapeAxis,
};
use crate::ui::status::NetworkShown;

/// The mark's box.
const MARK_WIDTH: f32 = 28.0;
const MARK_HEIGHT: f32 = 24.0;
/// The hexagon inside the box: 20 x 16 from (4, 4), points 4.5 deep.
const HEXAGON_INSET: f32 = 4.0;
const HEXAGON_POINT_DEPTH: f32 = 4.5;
/// The break in the line with no internet, at its centre.
const BREAK: f32 = 6.0;
/// The steps a focus session's line drains in.
pub const FOCUS_STEPS: u8 = 28;

/// How the mark reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum MarkLook {
    /// A neutral hexagon: premium at rest.
    Rest,
    /// An accent hexagon: console at rest.
    Console,
    /// An accent hexagon with a washed fill: Start is open.
    Open,
}

/// The state of the machine the mark carries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkState {
    #[default]
    Rest,
    /// Windows finds no internet: the line breaks.
    Offline,
    /// Energy saver is on: the hexagon calms.
    Saver,
    /// A focus session runs: the line is lit for `lit` of `FOCUS_STEPS`.
    Focus { lit: u8 },
    /// Quiet mode is on: the line goes quiet.
    Quiet,
}

impl MarkState {
    /// The state to carry: none when the person turned the living mark off,
    /// else no internet first, then energy saver, then `calm`, Focus's or
    /// Quiet mode's. A network not read yet says nothing.
    pub fn of(network: &NetworkShown, energy_saver: bool, living: bool, calm: MarkState) -> MarkState {
        match (living, network.offline(), energy_saver) {
            (false, ..) => MarkState::Rest,
            (true, true, _) => MarkState::Offline,
            (true, false, true) => MarkState::Saver,
            (true, false, false) => calm,
        }
    }

    /// Focus's state with `left` of `total` seconds to go: the steps still
    /// lit, rounded up, so the line is whole at the start and empty only at
    /// the end.
    pub fn focus(left: i64, total: i64) -> MarkState {
        let steps = i64::from(FOCUS_STEPS);
        let lit = if total <= 0 { 0 } else { (left.clamp(0, total) * steps + total - 1) / total };
        MarkState::Focus { lit: lit as u8 }
    }

    /// Whether a console bar draws the glow behind the mark: never behind a
    /// custom picture, and never while energy saver calms it.
    pub(in crate::ui) fn glows(self, console: bool, custom_picture: bool) -> bool {
        console && !custom_picture && self != MarkState::Saver
    }
}

/// The mark's hexagon, for a mark centred on `center`.
pub(in crate::ui) fn mark_hexagon(center: LogicalPoint) -> Shape {
    let left = center.x - MARK_WIDTH / 2.0;
    let top = center.y - MARK_HEIGHT / 2.0;
    Shape::Hexagon {
        bounds: LogicalRect {
            left: left + HEXAGON_INSET,
            top: top + HEXAGON_INSET,
            right: left + MARK_WIDTH - HEXAGON_INSET,
            bottom: top + MARK_HEIGHT - HEXAGON_INSET,
        },
        point_depth: HEXAGON_POINT_DEPTH,
        axis: ShapeAxis::Horizontal,
    }
}

/// The mark's width, for content laid out after it.
pub(in crate::ui) const fn mark_width() -> f32 {
    MARK_WIDTH
}

/// The corridor line's pieces across a box starting at `left`: whole, or
/// two equal halves around a centred break of whole device pixels.
pub(in crate::ui) fn line_pieces(left: f32, state: MarkState, pixel: f32) -> Vec<(f32, f32)> {
    let right = left + MARK_WIDTH;
    if state != MarkState::Offline {
        return vec![(left, right)];
    }
    let pixels = (MARK_WIDTH / pixel).round();
    let mut gap = (BREAK / pixel).round();
    if (pixels - gap) % 2.0 != 0.0 {
        gap += 1.0;
    }
    let half = (pixels - gap) / 2.0 * pixel;
    vec![(left, left + half), (right - half, right)]
}

/// Draw the mark centred on `center`, at rest.
pub(in crate::ui) fn draw_mark(
    context: &mut RenderContext<'_>,
    center: LogicalPoint,
    look: MarkLook,
    palette: &Palette,
) -> Result<(), RenderError> {
    draw_mark_carrying(context, center, (look, MarkState::Rest), palette)
}

/// Draw the mark centred on `center`, carrying `state`.
pub(in crate::ui) fn draw_mark_carrying(
    context: &mut RenderContext<'_>,
    center: LogicalPoint,
    (look, state): (MarkLook, MarkState),
    palette: &Palette,
) -> Result<(), RenderError> {
    let scale = context.dpi_scale();
    let stroke = scale.glyph_stroke();
    let hexagon = mark_hexagon(center);
    if look == MarkLook::Open {
        context.fill_shape(&hexagon, Fill::Solid(palette.accent_open))?;
    }
    let outline = match (state, look) {
        (MarkState::Saver, _) => palette.text_secondary,
        (_, MarkLook::Rest) => palette.text_primary,
        (_, MarkLook::Console | MarkLook::Open) => palette.accent,
    };
    context.stroke_shape(&hexagon, stroke, outline)?;

    // The corridor runs the box's full width, over the hexagon's points.
    let line_thickness = stroke + scale.device_pixel();
    let left = center.x - MARK_WIDTH / 2.0;
    let piece = |left: f32, right: f32| LogicalRect {
        left,
        top: center.y - line_thickness / 2.0,
        right,
        bottom: center.y + line_thickness / 2.0,
    };
    if let MarkState::Focus { lit } = state {
        let pixel = scale.device_pixel();
        let lit_right = left + (MARK_WIDTH * f32::from(lit) / f32::from(FOCUS_STEPS) / pixel).round() * pixel;
        context.fill_rect(piece(left, left + MARK_WIDTH), palette.stroke_subtle)?;
        return if lit_right > left { context.fill_rect(piece(left, lit_right), palette.accent) } else { Ok(()) };
    }
    let colour = if state == MarkState::Quiet { palette.text_tertiary } else { palette.accent };
    for (left, right) in line_pieces(left, state, scale.device_pixel()) {
        context.fill_rect(piece(left, right), colour)?;
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MARK_WIDTH, MarkState, line_pieces};
    use crate::ui::status::{LinkShown, NetworkShown};

    #[test]
    fn the_mark_carries_no_internet_first_then_energy_saver_and_nothing_when_off() {
        let online = NetworkShown::Connected { link: LinkShown::Wireless, internet: true, name: None };
        let limited = NetworkShown::Connected { link: LinkShown::Wired, internet: false, name: None };
        let rest = MarkState::Rest;
        assert_eq!(MarkState::of(&online, false, true, rest), MarkState::Rest);
        assert_eq!(MarkState::of(&online, true, true, rest), MarkState::Saver);
        assert_eq!(MarkState::of(&limited, false, true, rest), MarkState::Offline);
        assert_eq!(MarkState::of(&limited, true, true, rest), MarkState::Offline, "no internet comes first");
        assert_eq!(MarkState::of(&NetworkShown::NotConnected, true, true, rest), MarkState::Offline);
        assert_eq!(MarkState::of(&NetworkShown::Unknown, false, true, rest), MarkState::Rest, "not read says nothing");
        assert_eq!(MarkState::of(&NetworkShown::Unknown, true, true, rest), MarkState::Saver);
        for network in [online.clone(), limited.clone(), NetworkShown::NotConnected] {
            assert_eq!(MarkState::of(&network, true, false, MarkState::Quiet), MarkState::Rest, "the switch turns it off");
        }
        assert_eq!(MarkState::of(&online, false, true, MarkState::Quiet), MarkState::Quiet, "quiet comes last");
        assert_eq!(MarkState::of(&online, true, true, MarkState::Quiet), MarkState::Saver);
        assert_eq!(MarkState::of(&limited, false, true, MarkState::Focus { lit: 3 }), MarkState::Offline);
        assert_eq!(MarkState::of(&online, false, true, MarkState::Focus { lit: 3 }), MarkState::Focus { lit: 3 });
    }

    #[test]
    fn the_console_glow_goes_under_energy_saver_and_behind_a_picture() {
        assert!(MarkState::Rest.glows(true, false) && MarkState::Offline.glows(true, false));
        assert!(!MarkState::Saver.glows(true, false), "energy saver calms the glow");
        assert!(!MarkState::Rest.glows(true, true), "a custom picture has none");
        assert!(!MarkState::Rest.glows(false, false), "only a console bar glows");
    }

    #[test]
    fn the_break_is_centred_with_equal_whole_pixel_halves_at_every_scale() {
        assert_eq!(line_pieces(10.0, MarkState::Rest, 1.0), [(10.0, 10.0 + MARK_WIDTH)]);
        assert_eq!(line_pieces(10.0, MarkState::Saver, 0.5), [(10.0, 10.0 + MARK_WIDTH)]);
        for pixel in [1.0_f32, 0.8, 1.0 / 1.5, 1.0 / 1.75, 0.5] {
            let pieces = line_pieces(0.0, MarkState::Offline, pixel);
            let [(first_left, first_right), (second_left, second_right)] = pieces[..] else {
                panic!("two halves at {pixel}");
            };
            let (first, second) = (first_right - first_left, second_right - second_left);
            assert!((first - second).abs() < 1e-4, "equal halves at {pixel}");
            let gap = second_left - first_right;
            assert!(gap >= 6.0 - pixel && gap <= 6.0 + 2.0 * pixel, "{gap} at {pixel}");
            assert!(((first / pixel) - (first / pixel).round()).abs() < 1e-3, "whole pixels at {pixel}");
            assert!((first_left + second_right - MARK_WIDTH).abs() < 1e-4, "centred at {pixel}");
        }
    }

    #[test]
    fn a_focus_line_drains_in_whole_steps_and_empties_only_at_the_end() {
        use super::FOCUS_STEPS;
        assert_eq!(MarkState::focus(1500, 1500), MarkState::Focus { lit: FOCUS_STEPS });
        assert_eq!(MarkState::focus(1, 1500), MarkState::Focus { lit: 1 }, "a second left still lights a step");
        assert_eq!(MarkState::focus(0, 1500), MarkState::Focus { lit: 0 });
        assert_eq!(MarkState::focus(750, 1500), MarkState::Focus { lit: 14 });
        assert_eq!(MarkState::focus(-5, 1500), MarkState::Focus { lit: 0 });
        assert_eq!(MarkState::focus(9000, 1500), MarkState::Focus { lit: FOCUS_STEPS });
        assert_eq!(MarkState::focus(10, 0), MarkState::Focus { lit: 0 });
    }
}
