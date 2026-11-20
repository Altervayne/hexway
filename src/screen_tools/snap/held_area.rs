//! A held area, changed before it is recorded, captured or read: a press on
//! one of its eight handles drags that corner or side, a press inside it
//! moves it whole, and the arrows move it a pixel, ten with Shift. A press
//! that stays within the drag threshold is a click and moves nothing. It
//! stays on the screen it was held on. A press outside it lets the hold go
//! and is heard afresh, as a first press would be, so a click on a window or
//! a new drag sets the area again. In Region, a handle's sides and a moved
//! area are pulled onto the lines drawing snaps to, as the remembered snapping
//! mode and Ctrl say (`held_pull`); the arrows never pull, and Text never snaps.

// -- Crate Imports --
use super::super::session::frame_set::{VirtualPoint, VirtualRect};
use super::super::session::session_state::Intent;
use super::capture_kinds::{Desk, Held, SnapAction, SnapMode};
use super::grip_shape::{GripShape, followed, grip_shape};
use super::held_pull::{drag_sides, kept_on, pull_move, pull_sides, shifted, still_on};
use super::selection::drawn;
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

/// The pixel at the middle of `area`, which says which screen holds it.
fn middle(area: VirtualRect) -> VirtualPoint {
    VirtualPoint { x: (area.left + area.right) / 2, y: (area.top + area.bottom) / 2 }
}

/// The pixel a handle places along one axis: the moved side of `now` (the one
/// that is not where the fixed side of `before` is), or, for a handle that
/// moves nothing on this axis, the pointer's place on the side, kept on it.
/// A high side is an exclusive edge, so its pixel is the last one inside.
fn placed_on((low_moves, high_moves): (bool, bool), now: (i32, i32), before: (i32, i32), pointer: i32) -> i32 {
    let last = now.1 - 1;
    match (low_moves, high_moves) {
        (true, _) if now.1 == before.1 => now.0,
        (true, _) => last,
        (_, true) if now.0 == before.0 => last,
        (_, true) => now.0,
        _ => pointer.clamp(now.0, last.max(now.0)),
    }
}

/// `area` moved by `across` and `down`, kept whole on `screen`.
fn moved_within(area: VirtualRect, (across, down): (i32, i32), screen: VirtualRect) -> VirtualRect {
    let across = across.clamp(screen.left - area.left, (screen.right - area.right).max(screen.left - area.left));
    let down = down.clamp(screen.top - area.top, (screen.bottom - area.bottom).max(screen.top - area.top));
    VirtualRect { left: area.left + across, top: area.top + down, right: area.right + across, bottom: area.bottom + down }
}

/// `area` at least a pixel across and down, inside `screen`: an emptied side
/// grows by one pixel, or, flush with the screen's right or bottom edge,
/// steps back from it instead.
fn at_least_a_pixel(area: VirtualRect, screen: VirtualRect) -> VirtualRect {
    let widened = |low: i32, high: i32, limit: i32| match high > low {
        true => (low, high),
        false => (low.min(limit - 1), low.min(limit - 1) + 1),
    };
    let ((left, right), (top, bottom)) = (widened(area.left, area.right, screen.right), widened(area.top, area.bottom, screen.bottom));
    VirtualRect { left, top, right, bottom }
}

impl SnapTool {
    /// The held area, while one is.
    pub fn held_area(&self) -> Option<VirtualRect> {
        self.shown.as_ref().filter(|_| self.held).map(|shown| shown.area)
    }

    /// The shape of what a press at `at` takes of the held area, on a screen
    /// of `dpi`.
    pub fn grip_shape_at(&self, at: VirtualPoint, dpi: u32) -> Option<GripShape> {
        grip_at(self.held_area()?, at, snap_reach(dpi)).map(grip_shape)
    }

    /// The shape of the grip being dragged, as it now moves, whatever the
    /// pointer's place.
    pub fn dragged_grip_shape(&self) -> Option<GripShape> {
        let Gripped { grip, area: before, .. } = self.grip?;
        Some(grip_shape(followed(grip, before, self.held_area()?)))
    }

    /// An intent on a held area: what it did, or none when the hold was let
    /// go and the intent is the tool's as if nothing were held.
    pub(super) fn on_held<Pixels: AsRef<[u8]>>(
        &mut self,
        intent: Intent,
        held: Held,
        desk: Desk<'_, Pixels>,
    ) -> Option<SnapAction> {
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
                (self.menu, self.last_click) = (false, None);
                let Some(grip) = grip_at(area, from, reach(from)) else {
                    return self.let_hold_go();
                };
                let screen = desk.frames.frame_holding(middle(area)).map_or(area, |frame| frame.bounds());
                self.grip = Some(Gripped { grip, from, area, screen });
                self.drag_grip(to, held, desk)
            }
            Intent::DragMoved { to, .. } => self.drag_grip(to, held, desk),
            Intent::DragEnded { to, .. } => {
                let action = self.drag_grip(to, held, desk);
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
        let screen = desk.frames.frame_holding(middle(area)).map_or(area, |frame| frame.bounds());
        self.replace(Some(drawn(moved_within(area, (across, down), screen), Vec::new()))) != SnapAction::Nothing
    }

    /// Where a dragged handle places: the corner it moves, or, for a side's
    /// handle, the point of that side nearest the pointer. None while the
    /// whole area moves or nothing is dragged.
    pub fn placing_at(&self) -> Option<VirtualPoint> {
        let Some(Gripped { grip: Grip::Sides { left, top, right, bottom }, area: before, .. }) = self.grip else {
            return None;
        };
        let (now, pointer) = (self.held_area()?, self.pointer?);
        let x = placed_on((left, right), (now.left, now.right), (before.left, before.right), pointer.x);
        let y = placed_on((top, bottom), (now.top, now.bottom), (before.top, before.bottom), pointer.y);
        Some(VirtualPoint { x, y })
    }

    /// The grip follows the pointer to `to`. In Region the sides it moves, or
    /// the area moved whole, are pulled onto the lines drawing snaps to, as
    /// the remembered mode and Ctrl say; the pull starts from where the
    /// pointer puts the area, never from where it was last pulled.
    fn drag_grip<Pixels: AsRef<[u8]>>(&mut self, to: VirtualPoint, held: Held, desk: Desk<'_, Pixels>) -> SnapAction {
        let Some(Gripped { grip, from, area, screen }) = self.grip else {
            return SnapAction::Nothing;
        };
        self.pointer = Some(to);
        let (across, down) = (to.x - from.x, to.y - from.y);
        let pulls = self.snaps(held) && self.mode == SnapMode::Region;
        let frame = desk.frames.frame_holding(middle(area)).filter(|_| pulls);
        let reach = frame.map_or(0, |frame| snap_reach(frame.dpi()));
        let (placed, wanted, caught) = match grip {
            Grip::Move => {
                let moved = moved_within(area, (across, down), screen);
                let (by, caught) = frame.map_or(((0, 0), Vec::new()), |frame| pull_move(frame, desk.windows, moved, reach));
                (moved_within(moved, by, screen), shifted(moved, by), caught)
            }
            Grip::Sides { left, top, right, bottom } => {
                let (dragged, moving) = drag_sides(area, [left, top, right, bottom], (across, down), screen);
                let (pulled, caught) =
                    frame.map_or((dragged, Vec::new()), |frame| pull_sides(frame, desk.windows, dragged, (&moving, reach)));
                (kept_on(pulled, screen), pulled, caught)
            }
        };
        let placed = at_least_a_pixel(placed, screen);
        self.replace(Some(drawn(placed, still_on(caught, wanted, placed))))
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
    use super::{Grip, at_least_a_pixel, grip_at};
    use crate::screen_tools::snap::capture_kinds::{Desk, Held, SnapAction, SnapKind, SnapMode, SnapOffer, SnapStage};
    use crate::screen_tools::snap::snap_tool::SnapTool;
    use crate::screen_tools::session::frame_set::{FrameSet, VirtualRect};
    use crate::screen_tools::session::session_state::Intent;
    use crate::screen_tools::test_support::{GREY, painted, point};

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    fn captured(area: VirtualRect) -> SnapAction {
        SnapAction::Capture(Some(area))
    }

    /// How a held area is taken: as the area it now is.
    type Takes = fn(VirtualRect) -> SnapAction;

    /// Each held area there is: its kind and mode, the stage it shows and
    /// what taking it asks for.
    const KINDS: [(SnapKind, SnapMode, SnapStage, Takes); 3] = [
        (SnapKind::Video, SnapMode::Region, SnapStage::HeldVideo, SnapAction::Record),
        (SnapKind::Photo, SnapMode::Region, SnapStage::HeldPhoto, captured),
        (SnapKind::Photo, SnapMode::Text, SnapStage::HeldText, SnapAction::Recognize),
    ];

    /// A tool of `kind` and `mode` holding an area drawn from (100, 100) to
    /// (300, 200) on a 600 x 500 screen.
    fn holding(frames: &FrameSet<Vec<u8>>, (kind, mode, stage): (SnapKind, SnapMode, SnapStage)) -> SnapTool {
        let desk = Desk { frames, windows: &[], boxes: &[] };
        let offer = SnapOffer { screens: 1, text: true, video: true };
        let mut tool = SnapTool::new(kind, mode, offer, 0);
        let (from, to) = (point(100, 100), point(300, 200));
        tool.on_intent(Intent::DragStarted { from, to }, Held::default(), desk);
        let held = tool.on_intent(Intent::DragEnded { from, to }, Held::default(), desk);
        assert_eq!(held, SnapAction::HoldArea(area(100, 100, 300, 200)), "{kind:?} {mode:?}");
        assert_eq!(tool.stage(), stage);
        tool
    }

    fn screen() -> FrameSet<Vec<u8>> {
        FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &[])])
    }

    #[test]
    fn an_emptied_area_is_a_pixel_across_and_inside_its_screen_even_flush_with_its_right_or_bottom_edge() {
        let screen = area(0, 0, 600, 500);
        let cases = [
            (area(300, 100, 300, 200), area(300, 100, 301, 200)),
            (area(600, 100, 600, 200), area(599, 100, 600, 200)),
            (area(100, 500, 300, 500), area(100, 499, 300, 500)),
            (area(600, 500, 600, 500), area(599, 499, 600, 500)),
            (area(0, 0, 0, 0), area(0, 0, 1, 1)),
            (area(100, 100, 300, 200), area(100, 100, 300, 200)),
        ];
        for (emptied, wanted) in cases {
            let made = at_least_a_pixel(emptied, screen);
            assert_eq!(made, wanted, "{emptied:?}");
            assert!(made.right > made.left && made.bottom > made.top && made.left >= 0 && made.right <= 600 && made.bottom <= 500);
        }
    }

    #[test]
    fn dragging_a_side_over_the_opposite_one_at_the_edge_leaves_a_pixel_on_the_screen() {
        let frames = screen();
        let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
        let mut tool = holding(&frames, (SnapKind::Photo, SnapMode::Region, SnapStage::HeldPhoto));
        tool.nudge_held((1000, 0), desk);
        let (from, to) = (point(400, 150), point(700, 150));
        tool.on_intent(Intent::DragStarted { from, to }, Held::default(), desk);
        tool.on_intent(Intent::DragEnded { from, to }, Held::default(), desk);
        assert_eq!(tool.held_area(), Some(area(599, 100, 600, 200)));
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
    fn a_handle_drags_its_corner_and_the_inside_moves_the_area_on_its_screen_in_every_kind() {
        let frames = screen();
        let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
        for (kind, mode, stage, takes) in KINDS {
            let mut tool = holding(&frames, (kind, mode, stage));
            let drag = |tool: &mut SnapTool, from, to| {
                let started = tool.on_intent(Intent::DragStarted { from, to }, Held::default(), desk);
                tool.on_intent(Intent::DragEnded { from, to }, Held::default(), desk);
                started
            };
            assert_eq!(drag(&mut tool, point(300, 200), point(350, 260)), SnapAction::Redraw, "{kind:?} {mode:?}");
            assert_eq!(tool.held_area(), Some(area(100, 100, 350, 260)), "the bottom-right corner followed");
            drag(&mut tool, point(200, 150), point(-500, 160));
            assert_eq!(tool.held_area(), Some(area(0, 110, 250, 270)), "moved whole, kept on its screen");
            assert!(tool.held());
            assert_eq!(tool.take_shown(), takes(area(0, 110, 250, 270)), "taken as adjusted");
        }
    }

    #[test]
    fn the_arrows_move_a_held_area_and_stop_at_its_screen_s_edge_in_every_kind() {
        let frames = screen();
        let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
        for (kind, mode, stage, takes) in KINDS {
            let mut tool = holding(&frames, (kind, mode, stage));
            assert!(tool.nudge_held((10, 1), desk));
            assert_eq!(tool.held_area(), Some(area(110, 101, 310, 201)));
            assert!(tool.nudge_held((1000, 0), desk));
            assert_eq!(tool.held_area(), Some(area(400, 101, 600, 201)));
            assert!(!tool.nudge_held((1, 0), desk), "already at the edge");
            assert_eq!(tool.take_shown(), takes(area(400, 101, 600, 201)), "{kind:?} {mode:?}: the nudged area is taken");
        }
    }

    #[test]
    fn a_press_outside_lets_the_hold_go_and_starts_over_in_every_kind() {
        let frames = screen();
        let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
        for (kind, mode, stage, _) in KINDS {
            let mut tool = holding(&frames, (kind, mode, stage));
            let (from, to) = (point(400, 300), point(500, 400));
            tool.on_intent(Intent::DragStarted { from, to }, Held::default(), desk);
            assert!(!tool.held() && tool.dragging(), "a new area is drawn");
            let again = tool.on_intent(Intent::DragEnded { from, to }, Held::default(), desk);
            assert_eq!(again, SnapAction::HoldArea(area(400, 300, 500, 400)), "{kind:?} {mode:?}");
        }
    }

    #[test]
    fn esc_lets_a_held_area_go_and_enter_takes_it_in_every_kind() {
        let frames = screen();
        let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
        for (kind, mode, stage, takes) in KINDS {
            let mut tool = holding(&frames, (kind, mode, stage));
            assert_eq!(tool.take_shown(), takes(area(100, 100, 300, 200)), "{kind:?} {mode:?}");
            assert!(tool.cancel(desk), "Esc lets go first");
            assert!(!tool.held());
        }
    }
}
