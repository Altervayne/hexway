//! A layer uncovered from one edge to the opposite one: its rectangle clip
//! grows across it while its content holds still, so a painted stroke is
//! drawn on as the clip passes. It runs once, when the layer is made; a
//! layer made again starts over. With animations off it shows whole at once;
//! a reduced motion keeps the real time, since what it shows measures a wait.

// -- Crate Imports --
use super::clip::{ClipEdges, EdgeRun};
use super::motion::{MotionScale, Timing};
use super::realized::Placement;

/// The edge a reveal starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealEdge {
    Left,
    Top,
    Right,
    Bottom,
}

/// `edges` with the clip growing across `placement` from `from` over
/// `timing`.
pub(super) fn uncover(
    edges: ClipEdges,
    placement: Placement,
    from: RevealEdge,
    timing: Timing,
    motion_scale: MotionScale,
) -> ClipEdges {
    let timing = match motion_scale {
        MotionScale::Off => motion_scale.apply(timing),
        MotionScale::Full | MotionScale::Reduced => timing,
    };
    let (width, height) = (placement.width, placement.height);
    let run = |from, to| EdgeRun { from, to, timing };
    match from {
        RevealEdge::Left => ClipEdges {
            right: run(0.0, width),
            ..edges
        },
        RevealEdge::Top => ClipEdges {
            bottom: run(0.0, height),
            ..edges
        },
        RevealEdge::Right => ClipEdges {
            left: Some(run(width, 0.0)),
            ..edges
        },
        RevealEdge::Bottom => ClipEdges {
            top: Some(run(height, 0.0)),
            ..edges
        },
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RevealEdge, uncover};
    use crate::render::layers::clip::{ClipEdges, EdgeRun};
    use crate::render::layers::motion::{Easing, MotionScale, Timing};
    use crate::render::layers::realized::Placement;

    const TRACE: Placement = Placement {
        x: 12.0,
        y: 300.0,
        width: 120.0,
        height: 4.0,
        radius: 2.0,
    };

    #[test]
    fn every_reveal_ends_with_the_clip_over_the_whole_layer() {
        let timing = Timing::new(400, Easing::Linear);
        let instant = Timing::new(0, Easing::Linear);
        let made = ClipEdges::settling(TRACE, (120.0, 4.0), instant, true);
        let cases = [
            (RevealEdge::Left, EdgeRun::at(0.0), EdgeRun::at(0.0), EdgeRun { from: 0.0, to: 120.0, timing }, EdgeRun::at(4.0)),
            (RevealEdge::Top, EdgeRun::at(0.0), EdgeRun::at(0.0), EdgeRun::at(120.0), EdgeRun { from: 0.0, to: 4.0, timing }),
            (RevealEdge::Right, EdgeRun { from: 120.0, to: 0.0, timing }, EdgeRun::at(0.0), EdgeRun::at(120.0), EdgeRun::at(4.0)),
            (RevealEdge::Bottom, EdgeRun::at(0.0), EdgeRun { from: 4.0, to: 0.0, timing }, EdgeRun::at(120.0), EdgeRun::at(4.0)),
        ];
        for (from, left, top, right, bottom) in cases {
            let edges = uncover(made, TRACE, from, timing, MotionScale::Full);
            assert_eq!(edges, ClipEdges { left: Some(left), top: Some(top), right, bottom, radius: 2.0 }, "{from:?}");
        }
    }

    #[test]
    fn a_reveal_shows_whole_at_once_with_animations_off_and_keeps_its_time_reduced() {
        let timing = Timing::new(400, Easing::Linear);
        let made = ClipEdges::settling(TRACE, (120.0, 4.0), Timing::new(0, Easing::Linear), true);
        let off = uncover(made, TRACE, RevealEdge::Right, timing, MotionScale::Off);
        assert!(off.left.is_some_and(|left| left.timing.is_instant() && left.to == 0.0));
        let reduced = uncover(made, TRACE, RevealEdge::Right, timing, MotionScale::Reduced);
        assert_eq!(reduced.left.map(|left| left.timing), Some(timing));
    }
}
