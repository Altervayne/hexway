//! A video's held area, changed before it is recorded: a press on one of its
//! eight handles drags that corner or side, a press inside it moves it whole,
//! and the arrows move it a pixel, ten with Shift. It stays on the screen it
//! was held on. A press outside it lets the hold go and is heard afresh, as
//! a first press would be, so a click on a window or a new drag sets the
//! area again.

// -- Crate Imports --
use super::super::session::frame_set::{VirtualPoint, VirtualRect};
use super::super::session::session_state::Intent;
use super::capture_kinds::{Desk, SnapAction};
use super::selection::{drawn, is_empty};
use super::snap_tool::SnapTool;
use super::window_snap::snap_reach;

/// What a press on a held area took: the whole area, or the sides a handle
/// moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Grip {
    Move,
    Sides { left: bool, top: bool, right: bool, bottom: bool },
}

/// A held area being dragged: by what, from where, and the area before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Gripped {
    grip: Grip,
    from: VirtualPoint,
    area: VirtualRect,
    /// The screen it stays on.
    screen: VirtualRect,
}

/// What a press at `at` takes of `area`, a handle within `reach` first.
pub(super) fn grip_at(area: VirtualRect, at: VirtualPoint, reach: i32) -> Option<Grip> {
    let near = |point: i32, line: i32| (point - line).abs() <= reach;
    let (middle_x, middle_y) = ((area.left + area.right) / 2, (area.top + area.bottom) / 2);
    for (x, left, right) in [(area.left, true, false), (middle_x, false, false), (area.right, false, true)] {
        for (y, top, bottom) in [(area.top, true, false), (middle_y, false, false), (area.bottom, false, true)] {
            let handle = left || right || top || bottom;
            if handle && near(at.x, x) && near(at.y, y) {
                return Some(Grip::Sides { left, top, right, bottom });
            }
        }
    }
    area.contains(at).then_some(Grip::Move)
}

/// `area` moved by `across` and `down`, kept whole on `screen`.
fn moved_within(area: VirtualRect, (across, down): (i32, i32), screen: VirtualRect) -> VirtualRect {
    let across = across.clamp(screen.left - area.left, (screen.right - area.right).max(screen.left - area.left));
    let down = down.clamp(screen.top - area.top, (screen.bottom - area.bottom).max(screen.top - area.top));
    VirtualRect { left: area.left + across, top: area.top + down, right: area.right + across, bottom: area.bottom + down }
}

impl SnapTool {
    /// The held area, while one is.
    pub fn held_area(&self) -> Option<VirtualRect> {
        self.shown.as_ref().filter(|_| self.held).map(|shown| shown.area)
    }

    /// An intent on a held area: what it did, or none when the hold was let
    /// go and the intent is the tool's as if nothing were held.
    pub(super) fn on_held<Pixels: AsRef<[u8]>>(&mut self, intent: Intent, desk: Desk<'_, Pixels>) -> Option<SnapAction> {
        let area = self.held_area()?;
        let reach = |at: VirtualPoint| desk.frames.frame_holding(at).map_or(8, |frame| snap_reach(frame.dpi()));
        Some(match intent {
            Intent::Aim { at } => {
                self.pointer = Some(at);
                SnapAction::Nothing
            }
            Intent::Click { at, .. } => {
                if std::mem::take(&mut self.menu) {
                    return Some(SnapAction::Redraw);
                }
                if grip_at(area, at, reach(at)).is_none() {
                    return self.let_hold_go();
                }
                SnapAction::Nothing
            }
            Intent::DragStarted { from, to } => {
                self.menu = false;
                let Some(grip) = grip_at(area, from, reach(from)) else {
                    return self.let_hold_go();
                };
                let middle = VirtualPoint { x: (area.left + area.right) / 2, y: (area.top + area.bottom) / 2 };
                let screen = desk.frames.frame_holding(middle).map_or(area, |frame| frame.bounds());
                self.grip = Some(Gripped { grip, from, area, screen });
                self.drag_grip(to)
            }
            Intent::DragMoved { to, .. } => self.drag_grip(to),
            Intent::DragEnded { to, .. } => {
                let action = self.drag_grip(to);
                self.grip = None;
                action
            }
            Intent::DragDropped => match self.grip.take() {
                Some(gripped) => self.replace(Some(drawn(gripped.area, Vec::new()))),
                None => SnapAction::Nothing,
            },
            Intent::Press { .. } | Intent::Nothing | Intent::Close(_) => SnapAction::Nothing,
        })
    }

    /// An arrow on a held area: it moves by `across` and `down`, kept on its
    /// screen. Returns whether it moved.
    pub fn nudge_held<Pixels: AsRef<[u8]>>(&mut self, (across, down): (i32, i32), desk: Desk<'_, Pixels>) -> bool {
        let Some(area) = self.held_area().filter(|_| self.grip.is_none()) else {
            return false;
        };
        let middle = VirtualPoint { x: (area.left + area.right) / 2, y: (area.top + area.bottom) / 2 };
        let screen = desk.frames.frame_holding(middle).map_or(area, |frame| frame.bounds());
        self.replace(Some(drawn(moved_within(area, (across, down), screen), Vec::new()))) != SnapAction::Nothing
    }

    /// The grip follows the pointer to `to`.
    fn drag_grip(&mut self, to: VirtualPoint) -> SnapAction {
        let Some(Gripped { grip, from, area, screen }) = self.grip else {
            return SnapAction::Nothing;
        };
        self.pointer = Some(to);
        let (across, down) = (to.x - from.x, to.y - from.y);
        let changed = match grip {
            Grip::Move => moved_within(area, (across, down), screen),
            Grip::Sides { left, top, right, bottom } => {
                let at = |moves: bool, side: i32, by: i32, low: i32, high: i32| if moves { (side + by).clamp(low, high) } else { side };
                let (x1, x2) = (at(left, area.left, across, screen.left, screen.right), at(right, area.right, across, screen.left, screen.right));
                let (y1, y2) = (at(top, area.top, down, screen.top, screen.bottom), at(bottom, area.bottom, down, screen.top, screen.bottom));
                VirtualRect { left: x1.min(x2), top: y1.min(y2), right: x1.max(x2), bottom: y1.max(y2) }
            }
        };
        let changed = if is_empty(changed) { VirtualRect { right: changed.left + 1, bottom: changed.top + 1, ..changed } } else { changed };
        self.replace(Some(drawn(changed, Vec::new())))
    }

    /// The hold goes: nothing is lit until the intent is heard afresh.
    fn let_hold_go(&mut self) -> Option<SnapAction> {
        (self.held, self.grip, self.shown, self.menu) = (false, None, None, false);
        None
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Grip, grip_at};
    use crate::screen_tools::snap::capture_kinds::{Desk, Held, SnapAction, SnapKind, SnapMode, SnapOffer, SnapStage};
    use crate::screen_tools::snap::snap_tool::SnapTool;
    use crate::screen_tools::session::frame_set::{FrameSet, VirtualRect};
    use crate::screen_tools::session::session_state::Intent;
    use crate::screen_tools::test_support::{GREY, painted, point};

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    /// A video tool holding an area drawn from (100, 100) to (300, 200) on a
    /// 600 x 500 screen.
    fn holding(frames: &FrameSet<Vec<u8>>) -> SnapTool {
        let desk = Desk { frames, windows: &[], boxes: &[] };
        let offer = SnapOffer { screens: 1, text: true, video: true };
        let mut tool = SnapTool::new(SnapKind::Video, SnapMode::Region, offer, 0);
        let (from, to) = (point(100, 100), point(300, 200));
        tool.on_intent(Intent::DragStarted { from, to }, Held::default(), desk);
        let held = tool.on_intent(Intent::DragEnded { from, to }, Held::default(), desk);
        assert_eq!(held, SnapAction::HoldArea(area(100, 100, 300, 200)));
        assert_eq!(tool.stage(), SnapStage::Held);
        tool
    }

    fn screen() -> FrameSet<Vec<u8>> {
        FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &[])])
    }

    #[test]
    fn a_press_takes_a_handle_its_sides_or_the_whole_area() {
        let held = area(100, 100, 300, 200);
        assert_eq!(grip_at(held, point(103, 97), 8), Some(Grip::Sides { left: true, top: true, right: false, bottom: false }));
        assert_eq!(grip_at(held, point(200, 205), 8), Some(Grip::Sides { left: false, top: false, right: false, bottom: true }));
        assert_eq!(grip_at(held, point(296, 150), 8), Some(Grip::Sides { left: false, top: false, right: true, bottom: false }));
        assert_eq!(grip_at(held, point(160, 140), 8), Some(Grip::Move));
        assert_eq!(grip_at(held, point(400, 400), 8), None);
    }

    #[test]
    fn a_handle_drags_its_corner_and_the_inside_moves_the_area_on_its_screen() {
        let frames = screen();
        let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
        let mut tool = holding(&frames);
        let drag = |tool: &mut SnapTool, from, to| {
            let started = tool.on_intent(Intent::DragStarted { from, to }, Held::default(), desk);
            tool.on_intent(Intent::DragEnded { from, to }, Held::default(), desk);
            started
        };
        assert_eq!(drag(&mut tool, point(300, 200), point(350, 260)), SnapAction::Redraw);
        assert_eq!(tool.held_area(), Some(area(100, 100, 350, 260)), "the bottom-right corner followed");
        drag(&mut tool, point(200, 150), point(-500, 160));
        assert_eq!(tool.held_area(), Some(area(0, 110, 250, 270)), "moved whole, kept on its screen");
        assert!(tool.held());
    }

    #[test]
    fn the_arrows_move_a_held_area_and_stop_at_its_screen_s_edge() {
        let frames = screen();
        let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
        let mut tool = holding(&frames);
        assert!(tool.nudge_held((10, 1), desk));
        assert_eq!(tool.held_area(), Some(area(110, 101, 310, 201)));
        assert!(tool.nudge_held((1000, 0), desk));
        assert_eq!(tool.held_area(), Some(area(400, 101, 600, 201)));
        assert!(!tool.nudge_held((1, 0), desk), "already at the edge");
    }

    #[test]
    fn a_press_outside_lets_the_hold_go_and_starts_over() {
        let frames = screen();
        let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
        let mut tool = holding(&frames);
        let (from, to) = (point(400, 300), point(500, 400));
        tool.on_intent(Intent::DragStarted { from, to }, Held::default(), desk);
        assert!(!tool.held() && tool.dragging(), "a new area is drawn");
        let again = tool.on_intent(Intent::DragEnded { from, to }, Held::default(), desk);
        assert_eq!(again, SnapAction::HoldArea(area(400, 300, 500, 400)));
    }

    #[test]
    fn esc_lets_a_held_area_go_and_enter_records_it() {
        let frames = screen();
        let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
        let mut tool = holding(&frames);
        assert_eq!(tool.take_shown(), SnapAction::Record(area(100, 100, 300, 200)));
        assert!(tool.cancel(desk), "Esc lets go first");
        assert!(!tool.held());
    }
}
