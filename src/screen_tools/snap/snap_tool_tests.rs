//! Hexsnap's tool driven as the session drives it: click against drag at the
//! screen's own threshold, an area too small to take, snapping and Ctrl, the
//! mode keys, Space's corner and Space's move, Esc's order, the delay, Text
//! and Video. A still's held area, adjusted and taken, is in
//! `held_photo_tests`; the levels and their steps in `box_steps_tests`.

// -- Crate Imports --
use super::capture_kinds::{Desk, Held, SnapAction, SnapKind, SnapMode, SnapOffer, SnapStage};
use super::selection::Taken;
use super::snap_tool::SnapTool;
use super::window_hits::HitWindow;
use crate::screen_tools::session::frame_set::{FrameSet, VirtualRect};
use crate::screen_tools::session::session_state::{Intent, SessionInput, SessionState, drag_threshold};
use crate::screen_tools::test_support::{GREY, ORANGE, TEAL, painted, point, solid};

fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
    VirtualRect { left, top, right, bottom }
}

/// A grey screen at `dpi` with a teal window from 100 to 500 across and 100
/// to 400 down and an orange swatch in it from 150 to 250 and 150 to 230.
fn screen(dpi: u32) -> FrameSet<Vec<u8>> {
    let shapes = [(area(100, 100, 500, 400), TEAL), (area(150, 150, 250, 230), ORANGE)];
    FrameSet::new(vec![painted((0, 0), (600, 500), dpi, GREY, &shapes)])
}

fn windows() -> Vec<HitWindow> {
    vec![HitWindow::new(7, area(100, 100, 500, 400), &[], true), HitWindow::new(8, area(520, 20, 580, 90), &[], true)]
}

fn offer(screens: usize, text: bool, video: bool) -> SnapOffer {
    SnapOffer { screens, text, video }
}

fn photo(mode: SnapMode) -> SnapTool {
    SnapTool::new(SnapKind::Photo, mode, offer(1, true, false), 0)
}

const FREE: Held = Held { control: false, space: false };

#[test]
fn a_press_within_four_dip_at_150_percent_is_a_click_that_holds_the_window_and_past_it_draws() {
    let (frames, windows) = (screen(144), windows());
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let mut session = SessionState::new(false, drag_threshold(144));
    let mut tool = photo(SnapMode::Region);
    let mut feed = |input, tool: &mut SnapTool| tool.on_intent(session.handle(input), FREE, desk);
    feed(SessionInput::Moved { point: point(450, 380), buttons_held: false }, &mut tool);
    feed(SessionInput::Pressed { point: point(450, 380), shift: false }, &mut tool);
    feed(SessionInput::Moved { point: point(456, 380), buttons_held: true }, &mut tool);
    let click = feed(SessionInput::Released { point: point(456, 380), buttons_held: false }, &mut tool);
    assert_eq!(click, SnapAction::HoldArea(area(100, 100, 500, 400)), "six pixels is still a click at 150 percent");
    assert_eq!(tool.stage(), SnapStage::HeldPhoto, "the click holds the window, it does not take it");
    assert!(tool.cancel(desk));
    feed(SessionInput::Pressed { point: point(300, 250), shift: false }, &mut tool);
    feed(SessionInput::Moved { point: point(307, 270), buttons_held: true }, &mut tool);
    assert!(tool.dragging(), "seven pixels draws");
    assert_eq!(tool.stage(), SnapStage::Drawing);
    let released = feed(SessionInput::Released { point: point(380, 330), buttons_held: false }, &mut tool);
    assert_eq!(released, SnapAction::HoldArea(area(300, 250, 380, 330)), "a photo's area is held on release");
    assert_eq!(tool.take_shown(), SnapAction::Capture(Some(area(300, 250, 380, 330))), "Enter takes it");
}

#[test]
fn an_area_with_no_height_takes_nothing_and_aims_again() {
    let (frames, windows) = (screen(96), windows());
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let mut tool = photo(SnapMode::Region);
    let (from, to) = (point(300, 250), point(380, 250));
    tool.on_intent(Intent::DragStarted { from, to }, FREE, desk);
    assert_eq!(tool.on_intent(Intent::DragEnded { from, to }, FREE, desk), SnapAction::Redraw);
    assert!(!tool.held(), "nothing is held");
    assert_eq!(tool.shown().map(|shown| shown.taken), Some(Taken::Window(0)), "back to the window under the pointer");
}

#[test]
fn a_drawn_side_snaps_to_a_content_edge_and_ctrl_keeps_it_where_the_hand_put_it() {
    let (frames, windows) = (screen(96), Vec::new());
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let mut tool = photo(SnapMode::Region);
    let (from, to) = (point(145, 140), point(320, 240));
    tool.on_intent(Intent::DragStarted { from, to }, FREE, desk);
    let snapped = tool.shown().expect("drawn");
    assert_eq!((snapped.area.left, snapped.snapped.len()), (150, 1), "the left side caught the swatch's edge");
    let control = Held { control: true, space: false };
    tool.on_intent(Intent::DragMoved { from, to }, control, desk);
    let free = tool.shown().expect("drawn");
    assert_eq!((free.area.left, free.snapped.len()), (145, 0), "Ctrl held: no snap");
    tool.on_intent(Intent::DragMoved { from, to: point(321, 240) }, FREE, desk);
    assert_eq!(tool.shown().map(|shown| shown.area.left), Some(150), "letting go resumes it");
}

#[test]
fn with_snapping_remembered_off_a_drawn_side_stays_free_and_ctrl_snaps_it_once() {
    let (frames, windows) = (screen(96), Vec::new());
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let mut tool = photo(SnapMode::Region).with_snapping(false);
    let (from, to) = (point(145, 140), point(320, 240));
    tool.on_intent(Intent::DragStarted { from, to }, FREE, desk);
    let free = tool.shown().expect("drawn");
    assert_eq!((free.area.left, free.snapped.len()), (145, 0), "off: the hand's place");
    let control = Held { control: true, space: false };
    tool.on_intent(Intent::DragMoved { from, to }, control, desk);
    let once = tool.shown().expect("drawn");
    assert_eq!((once.area.left, once.snapped.len()), (150, 1), "off, Ctrl held: the left side catches the swatch");
    tool.on_intent(Intent::DragMoved { from, to: point(321, 240) }, FREE, desk);
    assert_eq!(tool.shown().map(|shown| shown.area.left), Some(145), "letting go restores the remembered mode");
    let space = Held { control: true, space: true };
    tool.on_intent(Intent::DragMoved { from, to: point(322, 240) }, space, desk);
    assert_eq!(tool.shown().map(|shown| shown.snapped.len()), Some(0), "Space moves the area and never snaps");
    assert!(!tool.snapping(), "no gesture changed the mode");
}

#[test]
fn space_held_during_a_drag_moves_the_whole_area() {
    let frames = FrameSet::new(vec![solid((0, 0), (600, 500), 96, GREY)]);
    let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
    let mut tool = photo(SnapMode::Region);
    let from = point(100, 100);
    tool.on_intent(Intent::DragStarted { from, to: point(200, 150) }, FREE, desk);
    let space = Held { control: false, space: true };
    tool.on_intent(Intent::DragMoved { from, to: point(230, 170) }, space, desk);
    assert_eq!(tool.shown().map(|shown| shown.area), Some(area(130, 120, 230, 170)), "moved, its size kept");
    tool.on_intent(Intent::DragMoved { from, to: point(250, 200) }, FREE, desk);
    assert_eq!(tool.shown().map(|shown| shown.area), Some(area(130, 120, 250, 200)), "released: it draws again");
}

#[test]
fn space_drops_a_corner_the_pointer_draws_from_exactly_and_enter_holds_it_then_takes_it() {
    let (frames, windows) = (screen(96), windows());
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let mut tool = photo(SnapMode::Region);
    assert!(!tool.anchor_here(), "no pointer yet");
    tool.on_intent(Intent::Aim { at: point(146, 140) }, FREE, desk);
    assert!(tool.anchor_here());
    assert!(!tool.anchor_here(), "one corner at a time");
    assert_eq!(tool.stage(), SnapStage::Anchored);
    tool.on_intent(Intent::Aim { at: point(321, 241) }, FREE, desk);
    let anchored = tool.shown().expect("drawn");
    assert_eq!((anchored.area, anchored.snapped.len()), (area(146, 140, 321, 241), 0), "a nudge is never snapped");
    assert_eq!(tool.take_shown(), SnapAction::HoldArea(area(146, 140, 321, 241)), "Enter with nothing held holds it");
    assert!(tool.anchor().is_none() && tool.held(), "the corner is spent");
    assert!(tool.nudge_held((1, 0), desk), "the arrows move the area now");
    assert_eq!(tool.take_shown(), SnapAction::Capture(Some(area(147, 140, 322, 241))), "Enter again takes it as it stands");
}

#[test]
fn esc_closes_the_menu_then_drops_the_corner_then_is_the_session_s() {
    let (frames, windows) = (screen(96), windows());
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let mut tool = photo(SnapMode::Region);
    tool.on_intent(Intent::Aim { at: point(200, 200) }, FREE, desk);
    tool.anchor_here();
    tool.toggle_menu();
    assert!(tool.cancel(desk) && !tool.menu_open(), "the menu first");
    assert!(tool.cancel(desk) && tool.anchor().is_none(), "then the corner");
    assert_eq!(tool.shown().map(|shown| shown.taken), Some(Taken::Window(0)), "aiming again");
    assert!(!tool.cancel(desk), "then the session closes");
}

#[test]
fn tab_and_shift_tab_cycle_the_modes_the_digits_jump_and_v_flips_the_kind() {
    let frames = FrameSet::new(vec![solid((0, 0), (600, 500), 96, GREY), solid((600, 0), (400, 300), 96, GREY)]);
    let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
    let mut tool = SnapTool::new(SnapKind::Photo, SnapMode::Text, offer(2, false, true), 0);
    assert_eq!(tool.mode(), SnapMode::Region, "Text without recognition opens Region");
    let modes = [SnapMode::Region, SnapMode::Window, SnapMode::Screen, SnapMode::AllScreens, SnapMode::Text];
    assert_eq!(tool.modes(), modes, "All screens with two screens");
    for wanted in [SnapMode::Window, SnapMode::Screen, SnapMode::AllScreens, SnapMode::Region] {
        assert!(tool.cycle_mode(true, desk));
        assert_eq!(tool.mode(), wanted, "Text is skipped while it cannot be taken");
    }
    assert!(tool.cycle_mode(false, desk) && tool.mode() == SnapMode::AllScreens, "Shift+Tab goes back round");
    assert!(tool.mode_at(2, desk) && tool.mode() == SnapMode::Window);
    assert!(!tool.mode_at(5, desk) && !tool.mode_at(9, desk), "Text, and no sixth place");
    assert!(tool.mode_at(4, desk) && tool.flip_kind(desk));
    assert_eq!((tool.kind(), tool.mode()), (SnapKind::Video, SnapMode::Region), "Video has no All screens");
    assert_eq!(tool.modes(), [SnapMode::Region, SnapMode::Window, SnapMode::Screen]);
    let one_screen = SnapTool::new(SnapKind::Photo, SnapMode::AllScreens, offer(1, true, true), 0);
    assert_eq!(one_screen.mode(), SnapMode::Region, "no All screens on one screen");
}

#[test]
fn window_screen_and_all_screens_light_what_they_take() {
    let frames = FrameSet::new(vec![solid((0, 0), (600, 500), 96, GREY), solid((600, 0), (400, 300), 96, GREY)]);
    let windows = windows();
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let mut tool = SnapTool::new(SnapKind::Photo, SnapMode::Window, offer(2, true, false), 0);
    tool.on_intent(Intent::Aim { at: point(150, 150) }, FREE, desk);
    assert_eq!(tool.stage(), SnapStage::WindowMode);
    assert_eq!(tool.on_intent(Intent::Click { at: point(150, 150), shift: false }, FREE, desk), SnapAction::Capture(Some(area(100, 100, 500, 400))));
    tool.set_mode(SnapMode::Screen, desk);
    assert_eq!(tool.on_intent(Intent::Click { at: point(700, 50), shift: false }, FREE, desk), SnapAction::Capture(Some(area(600, 0, 1000, 300))));
    tool.set_mode(SnapMode::AllScreens, desk);
    assert_eq!(tool.shown().map(|shown| shown.area), Some(area(0, 0, 1000, 500)));
    assert_eq!(tool.take_shown(), SnapAction::Capture(None), "every screen, stitched at its place");
}

#[test]
fn text_and_video_hold_their_area_on_release_and_text_is_read_on_enter() {
    let frames = FrameSet::new(vec![solid((0, 0), (600, 500), 96, GREY)]);
    let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
    let mut text = photo(SnapMode::Text);
    assert_eq!(text.on_intent(Intent::Click { at: point(10, 10), shift: false }, FREE, desk), SnapAction::Nothing);
    let (from, to) = (point(10, 10), point(90, 40));
    text.on_intent(Intent::DragStarted { from, to }, FREE, desk);
    assert_eq!(text.on_intent(Intent::DragEnded { from, to }, FREE, desk), SnapAction::HoldArea(area(10, 10, 90, 40)));
    assert_eq!(text.stage(), SnapStage::HeldText);
    assert_eq!(text.take_shown(), SnapAction::Recognize(area(10, 10, 90, 40)), "Enter reads the held area");
    let mut video = SnapTool::new(SnapKind::Video, SnapMode::Region, offer(1, true, true), 0);
    video.on_intent(Intent::DragStarted { from, to }, FREE, desk);
    assert_eq!(video.on_intent(Intent::DragEnded { from, to }, FREE, desk), SnapAction::HoldArea(area(10, 10, 90, 40)));
    assert!(video.held());
    assert_eq!(video.stage(), SnapStage::HeldVideo);
    assert_eq!(video.on_intent(Intent::Click { at: point(50, 20), shift: false }, FREE, desk), SnapAction::Nothing, "inside");
    let afresh = video.on_intent(Intent::Click { at: point(300, 300), shift: false }, FREE, desk);
    assert_eq!(afresh, SnapAction::HoldArea(area(0, 0, 600, 500)), "a click outside takes what it lands on instead");
    assert!(video.held());
    assert!(video.cancel(desk) && !video.held(), "Esc lets the held area go first");
}

#[test]
fn the_delay_menu_chooses_none_or_a_wait_and_video_has_none() {
    let mut tool = photo(SnapMode::Region);
    tool.toggle_menu();
    assert!(tool.menu_open());
    assert_eq!(tool.choose_delay(0), SnapAction::Redraw, "no delay keeps the overlay");
    assert_eq!((tool.menu_open(), tool.delay()), (false, 0));
    tool.toggle_menu();
    assert_eq!(tool.choose_delay(5), SnapAction::Delay(5));
    let mut video = SnapTool::new(SnapKind::Video, SnapMode::Region, offer(1, true, true), 0);
    video.toggle_menu();
    assert!(!video.menu_open());
}

#[test]
fn without_a_recorder_video_cannot_be_taken_and_a_stored_video_opens_photo() {
    let frames = FrameSet::new(vec![solid((0, 0), (600, 500), 96, GREY)]);
    let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
    let mut tool = SnapTool::new(SnapKind::Video, SnapMode::Window, offer(1, false, false), 0);
    assert_eq!((tool.kind(), tool.mode()), (SnapKind::Photo, SnapMode::Window), "a stored video opens a photo");
    assert!(!tool.can_take(SnapKind::Video) && tool.can_take(SnapKind::Photo));
    assert!(!tool.flip_kind(desk), "V does nothing");
    assert!(!tool.set_kind(SnapKind::Video, desk), "nor does the toggle");
    assert_eq!(tool.kind(), SnapKind::Photo);
    for _ in 0..4 {
        tool.cycle_mode(true, desk);
        assert_ne!(tool.mode(), SnapMode::Text, "Tab skips Text");
    }
}
