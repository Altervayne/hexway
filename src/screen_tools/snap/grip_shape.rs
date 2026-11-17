//! What the pointer shows over an overlay: the arrow on the bar, the shape of
//! the handle or the whole of a held area under it or being dragged, else the
//! cross. The bar wins over a handle, as a click does; a drag keeps its shape
//! wherever the pointer goes, and a handle dragged across the side facing it
//! shows the shape of the side it now moves. The shapes are neutral: the
//! platform names the cursors.

// -- Crate Imports --
use super::super::session::frame_set::VirtualRect;
use super::held_area::Grip;

/// How a held area's grip looks to the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GripShape {
    /// The whole area moves.
    Move,
    /// A left or right side.
    Horizontal,
    /// A top or bottom side.
    Vertical,
    /// The top left or bottom right corner.
    NwSe,
    /// The top right or bottom left corner.
    NeSw,
}

/// What an overlay's pointer shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayCursor {
    Arrow,
    Cross,
    Grip(GripShape),
}

/// What is true of the pointer over an overlay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CursorFacts {
    /// It is over the bar, its hint or its open menu, or the bar holds a press.
    pub on_bar: bool,
    /// The grip of a held area being dragged.
    pub dragged: Option<GripShape>,
    /// The grip a press at the pointer would take of a held area.
    pub under: Option<GripShape>,
}

/// The shape for `facts`. A press outside a held area lets it go and starts
/// afresh, so outside it is the cross, as it is with nothing held.
pub fn overlay_cursor(facts: CursorFacts) -> OverlayCursor {
    match facts {
        CursorFacts { dragged: Some(shape), .. } => OverlayCursor::Grip(shape),
        CursorFacts { on_bar: true, .. } => OverlayCursor::Arrow,
        CursorFacts { under: Some(shape), .. } => OverlayCursor::Grip(shape),
        _ => OverlayCursor::Cross,
    }
}

/// The shape `grip` shows.
pub(super) fn grip_shape(grip: Grip) -> GripShape {
    let Grip::Sides { left, top, right, bottom } = grip else {
        return GripShape::Move;
    };
    match ((left || right), (top || bottom)) {
        (true, false) => GripShape::Horizontal,
        (false, true) => GripShape::Vertical,
        _ if (left && top) || (right && bottom) => GripShape::NwSe,
        _ => GripShape::NeSw,
    }
}

/// `grip` as it now moves, once its area went from `before` to `now`: a side
/// dragged past the one facing it leaves that one fixed and moves the other.
pub(super) fn followed(grip: Grip, before: VirtualRect, now: VirtualRect) -> Grip {
    let Grip::Sides { left, top, right, bottom } = grip else {
        return grip;
    };
    let (left, right) = along((left, right), (before.left, before.right), (now.left, now.right));
    let (top, bottom) = along((top, bottom), (before.top, before.bottom), (now.top, now.bottom));
    Grip::Sides { left, top, right, bottom }
}

/// One axis of `followed`: the low or the high side moves, and it crossed
/// when the facing side is no longer where it was.
fn along((low, high): (bool, bool), before: (i32, i32), now: (i32, i32)) -> (bool, bool) {
    match (low, high) {
        (true, _) if now.1 != before.1 => (false, true),
        (_, true) if now.0 != before.0 => (true, false),
        _ => (low, high),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CursorFacts, GripShape, OverlayCursor, followed, grip_shape, overlay_cursor};
    use crate::screen_tools::session::frame_set::{FrameSet, VirtualRect};
    use crate::screen_tools::session::session_state::Intent;
    use crate::screen_tools::snap::capture_kinds::{Desk, Held, SnapAction, SnapKind, SnapMode, SnapOffer};
    use crate::screen_tools::snap::held_area::Grip;
    use crate::screen_tools::snap::snap_tool::SnapTool;
    use crate::screen_tools::test_support::{GREY, painted, point};

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    fn screen() -> FrameSet<Vec<u8>> {
        FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &[])])
    }

    /// A tool of `kind` and `mode` holding (100, 100) to (300, 200).
    fn holding(frames: &FrameSet<Vec<u8>>, kind: SnapKind, mode: SnapMode) -> SnapTool {
        let desk = Desk { frames, windows: &[], boxes: &[] };
        let mut tool = SnapTool::new(kind, mode, SnapOffer { screens: 1, text: true, video: true }, 0);
        let (from, to) = (point(100, 100), point(300, 200));
        tool.on_intent(Intent::DragStarted { from, to }, Held::default(), desk);
        let held = tool.on_intent(Intent::DragEnded { from, to }, Held::default(), desk);
        assert_eq!(held, SnapAction::HoldArea(rect(100, 100, 300, 200)), "{kind:?} {mode:?}");
        tool
    }

    #[test]
    fn each_handle_shows_its_shape_the_inside_moves_and_the_outside_is_the_cross() {
        let frames = screen();
        let kinds = [(SnapKind::Photo, SnapMode::Region), (SnapKind::Video, SnapMode::Region), (SnapKind::Photo, SnapMode::Text)];
        for (kind, mode) in kinds {
            let tool = holding(&frames, kind, mode);
            let shape = |x, y| tool.grip_shape_at(point(x, y), 96);
            let handles = [
                ((100, 100), GripShape::NwSe),
                ((200, 100), GripShape::Vertical),
                ((300, 100), GripShape::NeSw),
                ((100, 150), GripShape::Horizontal),
                ((300, 150), GripShape::Horizontal),
                ((100, 200), GripShape::NeSw),
                ((200, 200), GripShape::Vertical),
                ((300, 200), GripShape::NwSe),
            ];
            for ((x, y), wanted) in handles {
                assert_eq!(shape(x, y), Some(wanted), "{kind:?} {mode:?} at {x},{y}");
            }
            assert_eq!(shape(200, 150), Some(GripShape::Move));
            assert_eq!(shape(400, 400), None, "outside");
            let facts = |under| CursorFacts { under, ..CursorFacts::default() };
            assert_eq!(overlay_cursor(facts(shape(400, 400))), OverlayCursor::Cross);
            assert_eq!(overlay_cursor(facts(shape(200, 150))), OverlayCursor::Grip(GripShape::Move));
        }
    }

    #[test]
    fn nothing_held_is_the_cross_in_every_tool() {
        for (kind, mode) in [(SnapKind::Photo, SnapMode::Region), (SnapKind::Video, SnapMode::Region), (SnapKind::Photo, SnapMode::Text)] {
            let tool = SnapTool::new(kind, mode, SnapOffer { screens: 1, text: true, video: true }, 0);
            assert_eq!(tool.grip_shape_at(point(200, 150), 96), None);
            assert_eq!(tool.dragged_grip_shape(), None);
        }
        assert_eq!(overlay_cursor(CursorFacts::default()), OverlayCursor::Cross, "aiming, Hexpick, Hexspan");
    }

    #[test]
    fn a_drag_keeps_its_shape_wherever_the_pointer_is_and_the_bar_does_not_take_it() {
        let frames = screen();
        let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
        let mut tool = holding(&frames, SnapKind::Photo, SnapMode::Region);
        let (from, to) = (point(300, 150), point(340, 150));
        tool.on_intent(Intent::DragStarted { from, to }, Held::default(), desk);
        assert_eq!(tool.dragged_grip_shape(), Some(GripShape::Horizontal));
        let facts = CursorFacts { on_bar: true, dragged: tool.dragged_grip_shape(), under: None };
        assert_eq!(overlay_cursor(facts), OverlayCursor::Grip(GripShape::Horizontal));
        tool.on_intent(Intent::DragEnded { from, to }, Held::default(), desk);
        assert_eq!(tool.dragged_grip_shape(), None);
        let mut moving = holding(&frames, SnapKind::Photo, SnapMode::Region);
        let (from, to) = (point(200, 150), point(210, 160));
        moving.on_intent(Intent::DragStarted { from, to }, Held::default(), desk);
        assert_eq!(moving.dragged_grip_shape(), Some(GripShape::Move));
    }

    #[test]
    fn the_bar_beats_a_handle_under_it_and_a_held_press_is_the_arrow() {
        let handle = Some(GripShape::NwSe);
        assert_eq!(overlay_cursor(CursorFacts { on_bar: true, dragged: None, under: handle }), OverlayCursor::Arrow);
        assert_eq!(overlay_cursor(CursorFacts { on_bar: true, ..CursorFacts::default() }), OverlayCursor::Arrow);
        assert_eq!(overlay_cursor(CursorFacts { under: handle, ..CursorFacts::default() }), OverlayCursor::Grip(GripShape::NwSe));
    }

    #[test]
    fn a_handle_dragged_across_its_opposite_side_shows_the_side_it_now_moves() {
        let before = rect(100, 100, 300, 200);
        let left = Grip::Sides { left: true, top: false, right: false, bottom: false };
        let right = Grip::Sides { left: false, top: false, right: true, bottom: false };
        assert_eq!(followed(left, before, rect(50, 100, 300, 200)), left, "not crossed");
        assert_eq!(followed(left, before, rect(300, 100, 350, 200)), right, "crossed");
        let top_left = Grip::Sides { left: true, top: true, right: false, bottom: false };
        let bottom_left = Grip::Sides { left: true, top: false, right: false, bottom: true };
        let bottom_right = Grip::Sides { left: false, top: false, right: true, bottom: true };
        assert_eq!(followed(top_left, before, rect(50, 200, 300, 250)), bottom_left, "down only");
        assert_eq!(followed(top_left, before, rect(300, 200, 350, 250)), bottom_right, "both");
        assert_eq!(grip_shape(top_left), GripShape::NwSe);
        assert_eq!(grip_shape(bottom_left), GripShape::NeSw);
        assert_eq!(grip_shape(followed(top_left, before, rect(50, 200, 300, 250))), GripShape::NeSw, "the diagonal turns");
        assert_eq!(grip_shape(Grip::Move), GripShape::Move);
    }
}
