//! A still's held area, as a session drives it: a release, a click or Enter
//! holds what is drawn or lit in Region and Text; the handles and arrows
//! adjust it; Enter, a double click or the bar's button takes it as it
//! stands; a press outside, and Esc, let it go. Window, Screen and All
//! screens take at once, and Video keeps its flow.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::capture_kinds::{Desk, Held, SnapAction, SnapKind, SnapMode, SnapOffer, SnapStage};
use super::snap_tool::SnapTool;
use super::take_area::DoubleClick;
use super::window_hits::HitWindow;
use crate::screen_tools::session::frame_set::{FrameSet, VirtualPoint, VirtualRect};
use crate::screen_tools::session::session_state::{Intent, SessionInput, SessionState, drag_threshold};
use crate::screen_tools::test_support::{GREY, TEAL, painted, point, solid};

const FREE: Held = Held { control: false, space: false };
const RULE: DoubleClick = DoubleClick { within: Duration::from_millis(500), apart: (4, 4) };

fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
    VirtualRect { left, top, right, bottom }
}

fn tool(kind: SnapKind, mode: SnapMode) -> SnapTool {
    SnapTool::new(kind, mode, SnapOffer { screens: 1, text: true, video: true }, 0)
}

fn bare() -> FrameSet<Vec<u8>> {
    FrameSet::new(vec![solid((0, 0), (600, 500), 96, GREY)])
}

/// A tool of `kind` and `mode` holding the area from (100, 100) to (300, 200).
fn holding(kind: SnapKind, mode: SnapMode, desk: Desk<'_, Vec<u8>>) -> SnapTool {
    let mut held = tool(kind, mode);
    let (from, to) = (point(100, 100), point(300, 200));
    held.on_intent(Intent::DragStarted { from, to }, FREE, desk);
    assert_eq!(held.on_intent(Intent::DragEnded { from, to }, FREE, desk), SnapAction::HoldArea(area(100, 100, 300, 200)));
    held
}

fn click(tool: &mut SnapTool, at: VirtualPoint, desk: Desk<'_, Vec<u8>>) -> SnapAction {
    tool.on_intent(Intent::Click { at, shift: false }, FREE, desk)
}

#[test]
fn a_click_on_a_lit_window_holds_it_and_enter_takes_it() {
    let frames = FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &[(area(100, 100, 500, 400), TEAL)])]);
    let windows = [HitWindow::new(7, area(100, 100, 500, 400), &[], true)];
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let mut region = tool(SnapKind::Photo, SnapMode::Region);
    assert_eq!(click(&mut region, point(300, 250), desk), SnapAction::HoldArea(area(100, 100, 500, 400)), "a click holds");
    assert_eq!((region.held(), region.stage()), (true, SnapStage::HeldPhoto));
    assert_eq!(region.take_shown(), SnapAction::Capture(Some(area(100, 100, 500, 400))), "Enter takes it");
    let mut no_window = tool(SnapKind::Photo, SnapMode::Region);
    assert_eq!(click(&mut no_window, point(450, 350), Desk { windows: &[], ..desk }), SnapAction::HoldArea(area(0, 0, 600, 500)), "the desktop, with no window under it");
}

#[test]
fn enter_with_nothing_held_holds_what_is_lit_and_enter_again_takes_it() {
    let frames = FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &[(area(100, 100, 500, 400), TEAL)])]);
    let windows = [HitWindow::new(7, area(100, 100, 500, 400), &[], true)];
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let mut region = tool(SnapKind::Photo, SnapMode::Region);
    assert_eq!(region.take_shown(), SnapAction::Nothing, "nothing lit yet");
    region.on_intent(Intent::Aim { at: point(300, 250) }, FREE, desk);
    region.toggle_menu();
    assert!(region.menu_open());
    assert_eq!(region.take_shown(), SnapAction::HoldArea(area(100, 100, 500, 400)));
    assert!(!region.menu_open(), "the Delay menu goes with the hold");
    assert_eq!(region.take_shown(), SnapAction::Capture(Some(area(100, 100, 500, 400))));
}

#[test]
fn text_holds_a_drawn_area_a_corner_s_area_or_nothing_and_reads_it_on_confirm() {
    let frames = bare();
    let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
    let mut text = tool(SnapKind::Photo, SnapMode::Text);
    assert_eq!(click(&mut text, point(50, 50), desk), SnapAction::Nothing, "a click selects nothing in Text");
    text.on_intent(Intent::Aim { at: point(50, 50) }, FREE, desk);
    assert!(text.anchor_here());
    text.on_intent(Intent::Aim { at: point(150, 90) }, FREE, desk);
    assert_eq!(click(&mut text, point(150, 90), desk), SnapAction::HoldArea(area(50, 50, 150, 90)), "a click with a corner dropped holds");
    assert_eq!(text.stage(), SnapStage::HeldText);
    assert_eq!(text.take_shown(), SnapAction::Recognize(area(50, 50, 150, 90)));
}

#[test]
fn a_nudge_and_a_handle_then_confirm_take_the_adjusted_rectangle() {
    let frames = bare();
    let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
    let adjusted = area(112, 105, 331, 221);
    for (mode, takes) in [(SnapMode::Region, SnapAction::Capture(Some(adjusted))), (SnapMode::Text, SnapAction::Recognize(adjusted))] {
        let mut held = holding(SnapKind::Photo, mode, desk);
        assert!(held.nudge_held((1, 0), desk) && held.nudge_held((10, 0), desk) && held.nudge_held((0, 5), desk));
        assert_eq!(held.held_area(), Some(area(111, 105, 311, 205)));
        let (from, to) = (point(311, 205), point(330, 221));
        held.on_intent(Intent::DragStarted { from, to }, FREE, desk);
        held.on_intent(Intent::DragEnded { from, to }, FREE, desk);
        assert_eq!(held.held_area(), Some(area(111, 105, 330, 221)), "the corner followed");
        assert!(held.nudge_held((1, 0), desk));
        assert_eq!(held.take_shown(), takes, "{mode:?}: the area is taken as adjusted, not as drawn");
    }
}

#[test]
fn a_press_outside_lets_the_hold_go_and_is_heard_afresh() {
    let frames = FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &[(area(100, 100, 500, 400), TEAL)])]);
    let windows = [HitWindow::new(7, area(100, 100, 500, 400), &[], true)];
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let mut held = holding(SnapKind::Photo, SnapMode::Region, desk);
    assert_eq!(click(&mut held, point(150, 150), desk), SnapAction::Nothing, "a click inside is no release");
    assert!(held.held());
    assert_eq!(click(&mut held, point(450, 350), desk), SnapAction::HoldArea(area(100, 100, 500, 400)), "a click outside holds what it lands on");
    let (from, to) = (point(520, 420), point(580, 480));
    held.on_intent(Intent::DragStarted { from, to }, FREE, desk);
    assert!(!held.held() && held.dragging(), "a press outside draws a new area");
    assert_eq!(held.on_intent(Intent::DragEnded { from, to }, FREE, desk), SnapAction::HoldArea(area(520, 420, 580, 480)));
}

#[test]
fn esc_lets_the_held_area_go_first_then_the_session_closes() {
    let frames = bare();
    let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
    let mut held = holding(SnapKind::Photo, SnapMode::Region, desk);
    assert!(held.cancel(desk) && !held.held(), "the held area goes");
    assert!(!held.cancel(desk), "then Esc is the session's");
}

#[test]
fn the_second_click_of_a_double_click_inside_the_held_area_confirms_and_a_slow_or_far_one_does_not() {
    let frames = bare();
    let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
    let start = Instant::now();
    let later = |milliseconds: u64| start + Duration::from_millis(milliseconds);
    let mut held = holding(SnapKind::Photo, SnapMode::Region, desk);
    assert!(!held.clicked_again(point(150, 150), start, RULE), "the first click is only noted");
    assert!(held.clicked_again(point(151, 149), later(300), RULE), "the second, close in time and place, is a double");
    assert_eq!(held.take_shown(), SnapAction::Capture(Some(area(100, 100, 300, 200))));
    let mut slow = holding(SnapKind::Photo, SnapMode::Region, desk);
    slow.clicked_again(point(150, 150), start, RULE);
    assert!(!slow.clicked_again(point(150, 150), later(501), RULE), "past the system's time");
    assert!(!slow.clicked_again(point(150, 150), later(1200), RULE), "still slow after the slow one");
    assert!(slow.clicked_again(point(150, 150), later(1300), RULE), "a quick one after it is a double");
    let mut far = holding(SnapKind::Photo, SnapMode::Region, desk);
    far.clicked_again(point(150, 150), start, RULE);
    assert!(!far.clicked_again(point(153, 150), later(100), RULE), "outside the system's rectangle");
    let mut outside = holding(SnapKind::Photo, SnapMode::Region, desk);
    outside.clicked_again(point(400, 400), start, RULE);
    assert!(!outside.clicked_again(point(400, 400), later(100), RULE), "a double outside the held area takes nothing");
}

#[test]
fn a_double_click_takes_a_text_area_and_never_a_video_s_nor_with_a_menu_open_nor_nothing_held() {
    let frames = bare();
    let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
    let start = Instant::now();
    let mut text = holding(SnapKind::Photo, SnapMode::Text, desk);
    text.clicked_again(point(150, 150), start, RULE);
    assert!(text.clicked_again(point(150, 150), start + Duration::from_millis(100), RULE));
    assert_eq!(text.take_shown(), SnapAction::Recognize(area(100, 100, 300, 200)));
    let mut video = holding(SnapKind::Video, SnapMode::Region, desk);
    video.clicked_again(point(150, 150), start, RULE);
    assert!(!video.clicked_again(point(150, 150), start + Duration::from_millis(100), RULE), "a video is recorded by Record");
    let mut free = tool(SnapKind::Photo, SnapMode::Region);
    free.clicked_again(point(150, 150), start, RULE);
    assert!(!free.clicked_again(point(150, 150), start + Duration::from_millis(100), RULE), "nothing is held");
}

/// A click as the host hears it: the double-click check first, then the tool.
fn heard(tool: &mut SnapTool, at: VirtualPoint, when: Instant, desk: Desk<'_, Vec<u8>>) -> SnapAction {
    match tool.clicked_again(at, when, RULE) {
        true => tool.take_shown(),
        false => click(tool, at, desk),
    }
}

#[test]
fn the_click_that_holds_is_never_the_first_of_a_double_click() {
    let frames = FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &[(area(100, 100, 500, 400), TEAL)])]);
    let windows = [HitWindow::new(7, area(100, 100, 500, 400), &[], true)];
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let start = Instant::now();
    let later = |milliseconds: u64| start + Duration::from_millis(milliseconds);
    let mut region = tool(SnapKind::Photo, SnapMode::Region);
    let at = point(300, 250);
    assert_eq!(heard(&mut region, at, start, desk), SnapAction::HoldArea(area(100, 100, 500, 400)));
    assert_eq!(heard(&mut region, at, later(100), desk), SnapAction::Nothing, "the second click is a first: still held");
    assert!(region.held());
    assert_eq!(heard(&mut region, at, later(200), desk), SnapAction::Capture(Some(area(100, 100, 500, 400))), "the third confirms");
    let mut outside = holding(SnapKind::Photo, SnapMode::Region, desk);
    heard(&mut outside, point(150, 150), start, desk);
    assert_eq!(heard(&mut outside, point(450, 350), later(50), desk), SnapAction::HoldArea(area(100, 100, 500, 400)), "outside lets go and holds");
    assert_eq!(heard(&mut outside, point(450, 350), later(100), desk), SnapAction::Nothing, "and the click inside it is a first");
    let mut text = tool(SnapKind::Photo, SnapMode::Text);
    text.on_intent(Intent::Aim { at: point(50, 50) }, FREE, desk);
    text.anchor_here();
    text.on_intent(Intent::Aim { at: point(150, 90) }, FREE, desk);
    assert_eq!(heard(&mut text, point(150, 90), start, desk), SnapAction::HoldArea(area(50, 50, 150, 90)));
    assert_eq!(heard(&mut text, point(149, 89), later(100), desk), SnapAction::Nothing);
    assert!(text.held());
}

#[test]
fn nothing_is_taken_while_a_handle_or_the_whole_area_is_being_dragged() {
    let frames = bare();
    let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
    for kind in [SnapKind::Photo, SnapKind::Video] {
        let mut held = holding(kind, SnapMode::Region, desk);
        let (from, to) = (point(200, 150), point(220, 160));
        held.on_intent(Intent::DragStarted { from, to }, FREE, desk);
        assert_eq!(held.take_shown(), SnapAction::Nothing, "{kind:?}: Enter, the button and a double click wait");
        held.on_intent(Intent::DragEnded { from, to }, FREE, desk);
        assert!(matches!(held.take_shown(), SnapAction::Capture(_) | SnapAction::Record(_)), "{kind:?}: and take once it is let go");
    }
}

#[test]
fn a_press_that_stays_within_the_threshold_is_a_click_that_leaves_the_area_where_it_is() {
    let frames = bare();
    let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
    let mut held = holding(SnapKind::Photo, SnapMode::Region, desk);
    let mut session = SessionState::new(false, drag_threshold(96));
    let mut feed = |input, tool: &mut SnapTool| tool.on_intent(session.handle(input), FREE, desk);
    feed(SessionInput::Moved { point: point(150, 150), buttons_held: false }, &mut held);
    feed(SessionInput::Pressed { point: point(150, 150), shift: false }, &mut held);
    feed(SessionInput::Moved { point: point(153, 152), buttons_held: true }, &mut held);
    let released = feed(SessionInput::Released { point: point(153, 152), buttons_held: false }, &mut held);
    assert_eq!(released, SnapAction::Nothing, "a click inside is nothing");
    assert_eq!(held.held_area(), Some(area(100, 100, 300, 200)), "the area did not move");
    feed(SessionInput::Pressed { point: point(150, 150), shift: false }, &mut held);
    feed(SessionInput::Moved { point: point(160, 150), buttons_held: true }, &mut held);
    feed(SessionInput::Released { point: point(160, 150), buttons_held: false }, &mut held);
    assert_eq!(held.held_area(), Some(area(110, 100, 310, 200)), "past the threshold it moves, by the whole drag");
}

#[test]
fn window_screen_and_all_screens_still_take_at_once_and_a_video_still_holds_in_each() {
    let frames = FrameSet::new(vec![solid((0, 0), (600, 500), 96, GREY), solid((600, 0), (400, 300), 96, GREY)]);
    let windows = [HitWindow::new(7, area(100, 100, 500, 400), &[], true)];
    let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
    let two = SnapOffer { screens: 2, text: true, video: true };
    for (mode, at, takes) in [
        (SnapMode::Window, point(150, 150), SnapAction::Capture(Some(area(100, 100, 500, 400)))),
        (SnapMode::Screen, point(700, 50), SnapAction::Capture(Some(area(600, 0, 1000, 300)))),
        (SnapMode::AllScreens, point(30, 30), SnapAction::Capture(None)),
    ] {
        let mut photo = SnapTool::new(SnapKind::Photo, mode, two, 0);
        photo.on_intent(Intent::Aim { at }, FREE, desk);
        assert_eq!(photo.take_shown(), takes, "{mode:?}: Enter takes at once");
        assert!(!photo.held(), "{mode:?}");
        assert_eq!(click(&mut photo, at, desk), takes, "{mode:?}: so does a click");
    }
    let mut video = SnapTool::new(SnapKind::Video, SnapMode::Window, two, 0);
    video.on_intent(Intent::Aim { at: point(150, 150) }, FREE, desk);
    assert_eq!(video.take_shown(), SnapAction::HoldArea(area(100, 100, 500, 400)));
    assert_eq!(video.take_shown(), SnapAction::Record(area(100, 100, 500, 400)));
}

#[test]
fn a_held_area_has_no_delay_menu_and_a_chosen_delay_closes_for_a_fresh_grab_as_before() {
    let frames = bare();
    let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
    let mut held = holding(SnapKind::Photo, SnapMode::Region, desk);
    held.toggle_menu();
    held.toggle_countdown_menu();
    assert!(!held.menu_open(), "neither menu opens on a held still");
    assert_eq!(held.choose_delay(5), SnapAction::Delay(5), "a delay still ends this grab for a fresh one");
    assert_eq!(held.choose_delay(0), SnapAction::Redraw);
}
