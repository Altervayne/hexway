//! A call for the person on a window button or row: a window asking for
//! attention, or an app's progress error or pause not yet seen. Each call's
//! plate is told apart by its shape as well as its colour: attention a flat
//! wash of the accent, an error or a pause a glow rising from the lane's side
//! (on console, a flat tint in a full one-pixel frame), so the lane's notch or
//! dashes say what the colour only hints at. A call breathes once in its
//! plate's colour, at a peak low enough to stay a breath. One plate per
//! button: an error first, then attention, then a pause.

// -- Crate Imports --
use crate::config::DockEdge;
use crate::render::theme::{CallShares, GlassCalls, Palette};
use crate::ui::bar::spec::BarLook;
use crate::render::{Color, Error as RenderError, Fill, RenderContext, Shape};

/// What calls for the person, in the order a plate shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CallKind {
    Error,
    Attention,
    Paused,
}

/// The call a button or row shows: its kind, and the breath it plays once
/// under its generation; `None` holds the plate still.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallShown {
    pub kind: CallKind,
    pub breath: Option<u64>,
}

/// A state's glow, strong on the lane's side and weak on the far side, the
/// console's tint and frame, and its breath's peak, as alphas of its colour.
struct Strengths {
    strong: f32,
    weak: f32,
    tint: f32,
    frame: f32,
    peak: f32,
}

const ERROR: Strengths = Strengths { strong: 0.30, weak: 0.06, tint: 0.16, frame: 0.80, peak: 0.12 };
const PAUSED: Strengths = Strengths { strong: 0.24, weak: 0.05, tint: 0.12, frame: 0.70, peak: 0.08 };
/// Attention's breath: the accent up to this and back.
const ATTENTION_PEAK: f32 = 0.12;

impl CallKind {
    /// The colour its plate and breath take.
    pub(in crate::ui) fn color(self, palette: &Palette) -> Color {
        match self {
            CallKind::Error => palette.status_critical,
            CallKind::Attention => palette.accent,
            CallKind::Paused => palette.status_paused,
        }
    }

    /// How far its breath rises over the plate.
    pub(in crate::ui) fn breath_peak(self) -> f32 {
        match self {
            CallKind::Error => ERROR.peak,
            CallKind::Attention => ATTENTION_PEAK,
            CallKind::Paused => PAUSED.peak,
        }
    }
}

/// A call's plate: its fill, and the frame drawn round it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct CallPlate {
    pub(in crate::ui) fill: Fill,
    pub(in crate::ui) frame: Option<Color>,
}

/// The side a plate's glow rises from: the bar's screen edge, where a
/// button's lane runs, or the bottom of a row, where a row's lane runs.
pub(in crate::ui) fn glow_toward(edge: DockEdge, row: bool) -> DockEdge {
    if row { DockEdge::Bottom } else { edge }
}

/// The plate of `kind` in `look`, held over glass to what its text allows.
pub(in crate::ui::bar) fn call_plate_in(kind: CallKind, look: &BarLook<'_>, toward: DockEdge) -> CallPlate {
    let plate = call_plate(kind, look.palette, look.spec.is_console(), toward);
    let Some(shares) = look.call_shares(kind) else {
        return plate;
    };
    CallPlate { fill: call_fill(kind, shares, toward), ..plate }
}

/// What the plate of `kind` is filled with over glass, `shares` being what its
/// text allows.
pub(in crate::ui) fn call_fill(kind: CallKind, shares: CallShares, toward: DockEdge) -> Fill {
    match kind {
        CallKind::Attention => Fill::Solid(shares.colour.with_alpha(shares.plate)),
        CallKind::Error | CallKind::Paused => glow(toward, shares.colour.with_alpha(shares.plate), shares.colour.with_alpha(shares.weak)),
    }
}

impl CallKind {
    /// What this call lays under a button's text, of `calls`.
    pub(in crate::ui) fn shares(self, calls: &GlassCalls) -> CallShares {
        match self {
            CallKind::Error => calls.error,
            CallKind::Attention => calls.attention,
            CallKind::Paused => calls.paused,
        }
    }
}

/// A fill `strong` on the side `toward` and `weak` across from it.
fn glow(toward: DockEdge, strong: Color, weak: Color) -> Fill {
    match toward {
        DockEdge::Bottom => Fill::VerticalGradient { top: weak, bottom: strong },
        DockEdge::Top => Fill::VerticalGradient { top: strong, bottom: weak },
        DockEdge::Left => Fill::HorizontalGradient { left: strong, right: weak },
        DockEdge::Right => Fill::HorizontalGradient { left: weak, right: strong },
    }
}

/// The plate of `kind` on a `console` bar or a premium one, its glow rising
/// from `toward`. Attention keeps its flat wash either way.
pub(in crate::ui) fn call_plate(kind: CallKind, palette: &Palette, console: bool, toward: DockEdge) -> CallPlate {
    let strengths = match kind {
        CallKind::Attention => return CallPlate { fill: Fill::Solid(palette.accent_open), frame: None },
        CallKind::Error => ERROR,
        CallKind::Paused => PAUSED,
    };
    let color = kind.color(palette);
    if console {
        return CallPlate { fill: Fill::Solid(color.with_alpha(strengths.tint)), frame: Some(color.with_alpha(strengths.frame)) };
    }
    CallPlate { fill: glow(toward, color.with_alpha(strengths.strong), color.with_alpha(strengths.weak)), frame: None }
}

/// Fill `shape` with `plate`, framed when it has a frame.
pub(in crate::ui) fn draw_call_plate(context: &mut RenderContext<'_>, shape: &Shape, plate: CallPlate) -> Result<(), RenderError> {
    context.fill_shape(shape, plate.fill)?;
    match plate.frame {
        Some(frame) => context.outline_shape(shape, frame),
        None => Ok(()),
    }
}

/// The call a tile holding several shows: the first kind in order, and the
/// newest breath handed to any of them.
pub(in crate::ui) fn worst_call(calls: impl Iterator<Item = Option<CallShown>>) -> Option<CallShown> {
    calls.flatten().fold(None, |worst: Option<CallShown>, call| match worst {
        None => Some(call),
        Some(held) => Some(CallShown { kind: held.kind.min(call.kind), breath: held.breath.max(call.breath) }),
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CallKind, CallPlate, CallShown, call_plate, glow_toward, worst_call};
    use crate::config::DockEdge;
    use crate::render::Fill;
    use crate::render::theme::Palette;

    const EDGES: [DockEdge; 4] = [DockEdge::Bottom, DockEdge::Top, DockEdge::Left, DockEdge::Right];

    /// The alpha at the edge `side` of a gradient fill, read off its ends.
    fn alpha_at(fill: Fill, side: DockEdge) -> f32 {
        match (fill, side) {
            (Fill::VerticalGradient { bottom, .. }, DockEdge::Bottom) | (Fill::VerticalGradient { top: bottom, .. }, DockEdge::Top) => bottom.alpha,
            (Fill::HorizontalGradient { left, .. }, DockEdge::Left) | (Fill::HorizontalGradient { right: left, .. }, DockEdge::Right) => left.alpha,
            other => panic!("not a gradient along {side:?}: {other:?}"),
        }
    }

    fn opposite(edge: DockEdge) -> DockEdge {
        match edge {
            DockEdge::Bottom => DockEdge::Top,
            DockEdge::Top => DockEdge::Bottom,
            DockEdge::Left => DockEdge::Right,
            DockEdge::Right => DockEdge::Left,
        }
    }

    #[test]
    fn the_glow_is_strong_on_the_lane_s_side_on_every_edge_and_weak_across() {
        let palette = Palette::CORRIDOR;
        for edge in EDGES {
            for (kind, strong, weak) in [(CallKind::Error, 0.30, 0.06), (CallKind::Paused, 0.24, 0.05)] {
                let plate = call_plate(kind, &palette, false, edge);
                assert_eq!(plate.frame, None, "premium has no frame");
                assert_eq!(alpha_at(plate.fill, edge), strong, "{kind:?} {edge:?}");
                assert_eq!(alpha_at(plate.fill, opposite(edge)), weak, "{kind:?} {edge:?}");
                let horizontal = matches!(plate.fill, Fill::VerticalGradient { .. });
                assert_eq!(horizontal, edge.is_horizontal(), "across the bar, never along it");
            }
        }
    }

    #[test]
    fn each_state_glows_in_its_own_colour() {
        let palette = Palette::CORRIDOR;
        let colour = |kind| match call_plate(kind, &palette, false, DockEdge::Bottom).fill {
            Fill::VerticalGradient { top, bottom } => (top.with_alpha(1.0), bottom.with_alpha(1.0)),
            other => panic!("{other:?}"),
        };
        assert_eq!(colour(CallKind::Error), (palette.status_critical, palette.status_critical));
        assert_eq!(colour(CallKind::Paused), (palette.status_paused, palette.status_paused));
    }

    #[test]
    fn console_plates_are_a_flat_tint_in_a_full_frame_and_attention_keeps_its_wash() {
        let palette = Palette::CORRIDOR;
        for edge in EDGES {
            let error = call_plate(CallKind::Error, &palette, true, edge);
            assert_eq!(error, CallPlate { fill: Fill::Solid(palette.status_critical.with_alpha(0.16)), frame: Some(palette.status_critical.with_alpha(0.80)) });
            let paused = call_plate(CallKind::Paused, &palette, true, edge);
            assert_eq!(paused, CallPlate { fill: Fill::Solid(palette.status_paused.with_alpha(0.12)), frame: Some(palette.status_paused.with_alpha(0.70)) });
            for console in [false, true] {
                let attention = call_plate(CallKind::Attention, &palette, console, edge);
                assert_eq!(attention, CallPlate { fill: Fill::Solid(palette.accent_open), frame: None }, "flat, framed by its ticks alone");
            }
        }
    }

    #[test]
    fn a_row_glows_from_its_bottom_and_a_button_from_its_screen_edge() {
        for edge in EDGES {
            assert_eq!(glow_toward(edge, true), DockEdge::Bottom);
            assert_eq!(glow_toward(edge, false), edge);
        }
    }

    #[test]
    fn each_kind_breathes_in_its_colour_at_its_own_peak() {
        let palette = Palette::CORRIDOR;
        assert_eq!((CallKind::Error.color(&palette), CallKind::Error.breath_peak()), (palette.status_critical, 0.12));
        assert_eq!((CallKind::Attention.color(&palette), CallKind::Attention.breath_peak()), (palette.accent, 0.12));
        assert_eq!((CallKind::Paused.color(&palette), CallKind::Paused.breath_peak()), (palette.status_paused, 0.08));
    }

    #[test]
    fn a_tile_of_several_shows_the_first_kind_in_order_and_the_newest_breath() {
        let call = |kind, breath| Some(CallShown { kind, breath });
        assert_eq!(worst_call([None, None].into_iter()), None);
        let paused_then_error = [call(CallKind::Paused, Some(9)), None, call(CallKind::Error, None)];
        assert_eq!(worst_call(paused_then_error.into_iter()), call(CallKind::Error, Some(9)));
        let attention_and_paused = [call(CallKind::Attention, Some(3)), call(CallKind::Paused, Some(4))];
        assert_eq!(worst_call(attention_and_paused.into_iter()), call(CallKind::Attention, Some(4)));
        assert_eq!(worst_call([call(CallKind::Paused, None)].into_iter()), call(CallKind::Paused, None));
        assert!(CallKind::Error < CallKind::Attention && CallKind::Attention < CallKind::Paused);
    }
}
