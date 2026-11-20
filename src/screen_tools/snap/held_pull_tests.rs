//! A held area adjusted against the lines drawing snaps to: a handle pulls
//! only its own sides, a moved area shifts whole, Ctrl, Text and the arrows
//! leave it as the hand puts it, and the loupe's centre is the point a
//! handle places.

// -- Crate Imports --
use super::capture_kinds::{Desk, Held, SnapKind, SnapMode, SnapOffer};
use super::window_hits::HitWindow;
use super::window_snap::{Catch, Side};
use super::snap_tool::SnapTool;
use crate::screen_tools::session::frame_set::{FrameSet, VirtualPoint, VirtualRect};
use crate::screen_tools::session::session_state::Intent;
use crate::screen_tools::test_support::{GREY, painted, point};

fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
    VirtualRect { left, top, right, bottom }
}

fn screen() -> FrameSet<Vec<u8>> {
    FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &[])])
}

/// One window from column 150 to 450 and row 20 to 450.
fn windows() -> [HitWindow; 1] {
    [HitWindow::new(1, area(150, 20, 450, 450), &[], true)]
}

/// A tool of `kind` and `mode` holding an area drawn from `from` to `to`, with
/// no window to snap to while it is drawn.
fn holding(frames: &FrameSet<Vec<u8>>, (kind, mode): (SnapKind, SnapMode), (from, to): (VirtualPoint, VirtualPoint)) -> SnapTool {
    let bare = Desk { frames, windows: &[], boxes: &[] };
    let mut tool = SnapTool::new(kind, mode, SnapOffer { screens: 1, text: true, video: true }, 0);
    tool.on_intent(Intent::DragStarted { from, to }, Held::default(), bare);
    tool.on_intent(Intent::DragEnded { from, to }, Held::default(), bare);
    assert!(tool.held());
    tool
}

const PHOTO: (SnapKind, SnapMode) = (SnapKind::Photo, SnapMode::Region);

/// A drag from `from` through each of `via`, left at the last one, with `held`.
fn drag(tool: &mut SnapTool, desk: Desk<'_, Vec<u8>>, held: Held, from: VirtualPoint, via: &[VirtualPoint]) {
    let mut at = via.iter().copied();
    let first = at.next().expect("a place to drag to");
    tool.on_intent(Intent::DragStarted { from, to: first }, held, desk);
    for to in at {
        tool.on_intent(Intent::DragMoved { from, to }, held, desk);
    }
}

fn snapped_sides(tool: &SnapTool) -> Vec<Side> {
    tool.shown().map(|shown| shown.snapped.iter().map(|found| found.side).collect()).unwrap_or_default()
}

#[test]
fn a_handle_pulls_only_its_own_sides_in_region_for_a_still_and_a_video() {
    let frames = screen();
    let windows = windows();
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    for kind in [SnapKind::Photo, SnapKind::Video] {
        // Its left side is four from the window's line: a handle on the right never touches it.
        let mut tool = holding(&frames, (kind, SnapMode::Region), (point(146, 100), point(300, 200)));
        drag(&mut tool, desk, Held::default(), point(300, 150), &[point(447, 150)]);
        assert_eq!(tool.held_area(), Some(area(146, 100, 450, 200)), "{kind:?}: the right side only");
        assert_eq!(snapped_sides(&tool), [Side::Right]);
        assert!(matches!(tool.shown().map(|shown| shown.snapped[0].catch), Some(Catch::Frame)));
        let mut tool = holding(&frames, (kind, SnapMode::Region), (point(146, 100), point(300, 200)));
        drag(&mut tool, desk, Held::default(), point(300, 200), &[point(447, 447)]);
        assert_eq!(tool.held_area(), Some(area(146, 100, 450, 450)), "{kind:?}: a corner pulls its two sides");
        assert_eq!(snapped_sides(&tool), [Side::Right, Side::Bottom]);
        let mut tool = holding(&frames, (kind, SnapMode::Region), (point(146, 100), point(300, 200)));
        drag(&mut tool, desk, Held::default(), point(146, 100), &[point(153, 25)]);
        assert_eq!(tool.held_area(), Some(area(150, 20, 300, 200)), "{kind:?}: the top left corner pulls both of its sides");
    }
}

#[test]
fn a_moved_area_keeps_its_size_and_shifts_by_the_nearer_side_s_delta_on_each_axis() {
    let frames = screen();
    let windows = windows();
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let mut tool = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    drag(&mut tool, desk, Held::default(), point(200, 150), &[point(202, 150)]);
    assert_eq!(tool.held_area(), Some(area(150, 100, 304, 200)), "the left side was two off: both shift two");
    assert_eq!(snapped_sides(&tool), [Side::Left]);
    drag(&mut tool, desk, Held::default(), point(200, 150), &[point(345, 150)]);
    let moved = tool.held_area().expect("held");
    assert_eq!((moved.right - moved.left, moved.bottom - moved.top), (154, 100), "the size never changes");
    assert_eq!(moved.left, 296, "the right side was one off 450: the nearer side wins");
    assert_eq!(snapped_sides(&tool), [Side::Right]);
    assert_eq!(tool.placing_at(), None, "a moved area is followed by the pointer, as ever");
}

#[test]
fn the_pull_is_read_from_the_pointer_not_the_last_pulled_area_so_nothing_creeps_or_sticks() {
    let frames = screen();
    let windows = windows();
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let mut tool = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    let right = |tool: &SnapTool| tool.held_area().map(|held| held.right);
    drag(&mut tool, desk, Held::default(), point(300, 150), &[point(446, 150)]);
    assert_eq!(right(&tool), Some(450));
    for (to, wanted) in [(440, 440), (446, 450), (442, 450), (441, 441), (300, 300)] {
        tool.on_intent(Intent::DragMoved { from: point(300, 150), to: point(to, 150) }, Held::default(), desk);
        assert_eq!(right(&tool), Some(wanted), "the pointer at {to}");
    }
    let mut moving = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    drag(&mut moving, desk, Held::default(), point(200, 150), &[point(202, 150), point(214, 150)]);
    assert_eq!(moving.held_area().map(|held| held.left), Some(160), "pulled at 148, then ten off the line: free of it");
}

#[test]
fn ctrl_held_skips_the_pull_and_text_and_the_arrows_never_pull() {
    let frames = screen();
    let windows = windows();
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let control = Held { control: true, space: false };
    let mut skipped = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    drag(&mut skipped, desk, control, point(300, 150), &[point(447, 150)]);
    assert_eq!((skipped.held_area(), snapped_sides(&skipped)), (Some(area(146, 100, 447, 200)), Vec::new()));
    let mut skipped = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    drag(&mut skipped, desk, control, point(200, 150), &[point(202, 150)]);
    assert_eq!(skipped.held_area(), Some(area(148, 100, 302, 200)), "a moved area as well");
    let mut text = holding(&frames, (SnapKind::Photo, SnapMode::Text), (point(146, 100), point(300, 200)));
    drag(&mut text, desk, Held::default(), point(300, 150), &[point(447, 150)]);
    assert_eq!((text.held_area(), snapped_sides(&text)), (Some(area(146, 100, 447, 200)), Vec::new()), "Text never snaps");
    let mut arrows = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    assert!(arrows.nudge_held((1, 0), desk));
    assert_eq!(arrows.held_area(), Some(area(147, 100, 301, 200)), "an arrow is a pixel, not a pull to 150");
    assert!(snapped_sides(&arrows).is_empty());
}

#[test]
fn with_snapping_remembered_off_a_held_area_is_free_and_ctrl_pulls_it_once() {
    let frames = screen();
    let windows = windows();
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let control = Held { control: true, space: false };
    let off = |frames: &FrameSet<Vec<u8>>| holding(frames, PHOTO, (point(146, 100), point(300, 200))).with_snapping(false);
    let mut resized = off(&frames);
    drag(&mut resized, desk, Held::default(), point(300, 150), &[point(447, 150)]);
    assert_eq!((resized.held_area(), snapped_sides(&resized)), (Some(area(146, 100, 447, 200)), Vec::new()), "off: free");
    let mut resized = off(&frames);
    drag(&mut resized, desk, control, point(300, 150), &[point(447, 150)]);
    assert_eq!(resized.held_area(), Some(area(146, 100, 450, 200)), "off, Ctrl: the right side pulls once");
    let mut moved = off(&frames);
    drag(&mut moved, desk, control, point(200, 150), &[point(202, 150)]);
    assert_eq!(moved.held_area(), Some(area(150, 100, 304, 200)), "a moved area as well");
}

#[test]
fn the_loupe_is_centred_on_the_point_a_handle_places() {
    let frames = screen();
    let windows = windows();
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let mut tool = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    assert_eq!(tool.placing_at(), None, "nothing dragged");
    drag(&mut tool, desk, Held::default(), point(303, 203), &[point(447, 447)]);
    assert_eq!(tool.placing_at(), Some(point(449, 449)), "the corner's last pixel inside, as pulled, not the pointer's");
    tool.on_intent(Intent::DragEnded { from: point(303, 203), to: point(447, 447) }, Held::default(), desk);
    assert_eq!(tool.placing_at(), None, "released");
    let mut edge = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    drag(&mut edge, desk, Held::default(), point(300, 150), &[point(447, 160)]);
    assert_eq!(edge.placing_at(), Some(point(449, 160)), "the side's last pixel, the pointer's place along it");
    edge.on_intent(Intent::DragMoved { from: point(300, 150), to: point(447, 400) }, Held::default(), desk);
    assert_eq!(edge.placing_at(), Some(point(449, 199)), "kept on the side");
    let mut top = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    drag(&mut top, desk, Held::default(), point(223, 100), &[point(230, 50)]);
    assert_eq!(top.placing_at(), Some(point(230, 50)), "a top handle: its row, the pointer's column");
    let mut past = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    drag(&mut past, desk, Held::default(), point(146, 150), &[point(350, 150)]);
    assert_eq!(past.held_area().map(|held| (held.left, held.right)), Some((300, 350)));
    assert_eq!(past.placing_at().map(|at| at.x), Some(349), "a side dragged past the other is still the one placed");
    let mut moved = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    drag(&mut moved, desk, Held::default(), point(200, 150), &[point(250, 160)]);
    assert_eq!(moved.placing_at(), None, "a whole move follows the pointer");
}

#[test]
fn a_high_side_places_its_last_pixel_inside_the_screen_and_a_low_side_its_own_line() {
    let frames = screen();
    let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
    let inside = |at: VirtualPoint| (0..600).contains(&at.x) && (0..500).contains(&at.y);
    let mut right = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    drag(&mut right, desk, Held::default(), point(300, 150), &[point(900, 150)]);
    assert_eq!(right.held_area().map(|held| held.right), Some(600));
    assert_eq!(right.placing_at(), Some(point(599, 150)));
    let mut bottom = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    drag(&mut bottom, desk, Held::default(), point(223, 200), &[point(223, 900)]);
    assert_eq!(bottom.placing_at(), Some(point(223, 499)));
    assert!(bottom.placing_at().is_some_and(inside) && right.placing_at().is_some_and(inside));
    let mut corner = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    drag(&mut corner, desk, Held::default(), point(300, 200), &[point(900, 900)]);
    assert_eq!(corner.placing_at(), Some(point(599, 499)), "right - 1, bottom - 1");
    let mut left = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    drag(&mut left, desk, Held::default(), point(146, 150), &[point(100, 150)]);
    assert_eq!(left.placing_at(), Some(point(100, 150)), "a low side is its own line");
    let mut top = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    drag(&mut top, desk, Held::default(), point(146, 100), &[point(140, 60)]);
    assert_eq!(top.placing_at(), Some(point(140, 60)));
}

#[test]
fn a_guide_stays_only_where_its_side_still_sits_on_the_line() {
    let frames = screen();
    let off = [HitWindow::new(1, area(-8, 20, 450, 450), &[], true)];
    let desk = Desk { frames: &frames, windows: &off, boxes: &[] };
    let mut tool = holding(&frames, PHOTO, (point(4, 100), point(300, 200)));
    drag(&mut tool, desk, Held::default(), point(4, 150), &[point(0, 150)]);
    assert_eq!(tool.held_area().map(|held| held.left), Some(0), "the line at -8 is off the screen: the side stops at its edge");
    assert!(snapped_sides(&tool).is_empty(), "no guide for a line the side is not on");
    // Pulled across, clamped down: the right side at the screen's edge is off its pulled line, the top is on its own.
    let windows = windows();
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let mut moved = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    drag(&mut moved, desk, Held::default(), point(200, 150), &[point(1100, 75)]);
    assert_eq!(moved.held_area(), Some(area(446, 20, 600, 120)), "size kept: clamped across, pulled down");
    assert_eq!(snapped_sides(&moved), [Side::Top], "the left side was pulled toward 450 and clamped back: no guide");
}

#[test]
fn a_handle_dragged_across_its_opposite_side_pulls_the_side_it_became() {
    let frames = screen();
    let across = [HitWindow::new(1, area(308, 20, 500, 450), &[], true)];
    let desk = Desk { frames: &frames, windows: &across, boxes: &[] };
    let mut tool = holding(&frames, PHOTO, (point(146, 100), point(300, 200)));
    drag(&mut tool, desk, Held::default(), point(146, 150), &[point(303, 150)]);
    assert_eq!(tool.held_area(), Some(area(300, 100, 308, 200)), "the old left side is the right one now, pulled onto 308");
    assert_eq!(snapped_sides(&tool), [Side::Right]);
}

#[test]
fn a_second_screen_reads_its_own_dpi_for_the_reach_and_its_own_pixels() {
    let frames = FrameSet::new(vec![
        painted((0, 0), (600, 500), 96, GREY, &[]),
        painted((600, 0), (600, 500), 192, GREY, &[]),
    ]);
    let windows = [HitWindow::new(1, area(800, 20, 1100, 450), &[], true)];
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let right = |tool: &SnapTool| tool.held_area().map(|held| held.right);
    // 12 off the line: past the 8 pixels of a 96 dpi screen, within the 16 of a 192 dpi one.
    let mut second = holding(&frames, PHOTO, (point(700, 100), point(900, 200)));
    drag(&mut second, desk, Held::default(), point(900, 150), &[point(1088, 150)]);
    assert_eq!(right(&second), Some(1100), "reach of the screen holding the area");
    let mut far = holding(&frames, PHOTO, (point(700, 100), point(900, 200)));
    drag(&mut far, desk, Held::default(), point(900, 150), &[point(1082, 150)]);
    assert_eq!(right(&far), Some(1082), "18 off is out of 16");
    let near_window = [HitWindow::new(1, area(300, 20, 400, 450), &[], true)];
    let desk = Desk { frames: &frames, windows: &near_window, boxes: &[] };
    let mut first = holding(&frames, PHOTO, (point(100, 100), point(200, 200)));
    drag(&mut first, desk, Held::default(), point(200, 150), &[point(388, 150)]);
    assert_eq!(right(&first), Some(388), "12 off on the 96 dpi screen is out of reach of 8");
}
