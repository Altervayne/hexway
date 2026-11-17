//! A hint is never a promise the tool does not keep: every gesture the tables
//! list for a screen tool runs through the tool that answers it. The keys
//! are checked against their matcher in `key_actions`. The wheel, which has
//! no matcher, is checked in the mouse handler's text.

// -- Crate Imports --
use crate::screen_tools::{
    BoxIndex, Desk, Frame, FrameSet, Held, HitWindow, Intent, Mode, Modifiers, PickAction, PickTool, SnapAction, SnapKind, SnapMode,
    SnapOffer, SnapStage, SnapTool, SpanAction, SpanTool, Unit, VirtualPoint, VirtualRect,
};
use super::active_tool::ToolKind;
use super::key_actions::{KeyAction, SnapKey, key_action};
use super::snap_input::wheel_steps_in;
use crate::platform::KeyEvent;
use crate::shortcuts::{POINTER_KEYS, Pointer, TOOL_KEYS, ToolScope};

const OVERLAY_INPUT: &str = include_str!("input.rs");

/// A 100 x 60 grey screen with an orange block from 20 to 60 across and 20
/// to 40 down.
fn desk() -> FrameSet<Vec<u8>> {
    let (width, height) = (100u32, 60u32);
    let mut bytes = Vec::new();
    for row in 0..height {
        for column in 0..width {
            let inside = (20..60).contains(&column) && (20..40).contains(&row);
            let (red, green, blue) = if inside { (240, 120, 20) } else { (40, 40, 40) };
            bytes.extend_from_slice(&[blue, green, red, 255]);
        }
    }
    FrameSet::new(vec![Frame::new(point(0, 0), width, height, 96, bytes).expect("a whole frame")])
}

fn point(x: i32, y: i32) -> VirtualPoint {
    VirtualPoint { x, y }
}

fn listed(id: &str) -> bool {
    POINTER_KEYS.iter().any(|key| key.id == id)
}

#[test]
fn a_click_in_spacing_copies_and_closes_and_with_shift_it_copies_and_stays_open() {
    assert!(listed("pointer.click_copy"));
    let desk = desk();
    let mut tool = SpanTool::new(Mode::Spacing, Unit::ScreenPixels, true);
    tool.on_intent(Intent::Aim { at: point(30, 30) }, Modifiers::default(), &desk);
    let click = |shift| Intent::Click { at: point(30, 30), shift };
    let closes = tool.on_intent(click(false), Modifiers::default(), &desk);
    assert!(matches!(closes, SpanAction::Copy { close: true, .. }), "{closes:?}");
    let stays = tool.on_intent(click(true), Modifiers::default(), &desk);
    assert!(matches!(stays, SpanAction::Copy { close: false, .. }), "{stays:?}");
}

#[test]
fn a_drag_in_line_or_box_measures_and_nothing_copies_until_a_key_asks() {
    assert!(listed("pointer.drag") && listed("pointer.drag_box"));
    let desk = desk();
    for mode in [Mode::Line, Mode::Box] {
        let mut tool = SpanTool::new(mode, Unit::ScreenPixels, false);
        let (from, to) = (point(10, 10), point(70, 50));
        tool.on_intent(Intent::DragStarted { from, to }, Modifiers::default(), &desk);
        let ended = tool.on_intent(Intent::DragEnded { from, to }, Modifiers::default(), &desk);
        assert_eq!(ended, SpanAction::Redraw, "{mode:?}: the release shows the measure, it does not copy");
        assert!(tool.shown().is_some(), "{mode:?}: the drag measured");
        assert!(tool.copied_text().is_some(), "{mode:?}: Enter has the measure to copy");
    }
}

#[test]
fn a_click_in_hexpick_picks_and_closes_and_with_shift_it_picks_and_stays_open() {
    assert!(listed("pointer.click_pick") && listed("pointer.shift_click"));
    let desk = desk();
    let mut tool = PickTool::new(1);
    let press = |shift| Intent::Press { at: point(30, 30), shift };
    let closes = tool.on_intent(press(false), &desk);
    assert!(matches!(closes, PickAction::Picked { close: true, .. }), "{closes:?}");
    let stays = tool.on_intent(press(true), &desk);
    assert!(matches!(stays, PickAction::Picked { close: false, .. }), "{stays:?}");
}

#[test]
fn every_hexsnap_gesture_the_tables_list_does_what_its_hint_says() {
    let desk = desk();
    let windows = [HitWindow::new(1, VirtualRect { left: 10, top: 10, right: 90, bottom: 55 }, &[], true)];
    let boxes: Vec<BoxIndex> = desk.frames().iter().map(BoxIndex::new).collect();
    let on = Desk { frames: &desk, windows: &windows, boxes: &boxes };
    let photo = |mode| SnapTool::new(SnapKind::Photo, mode, SnapOffer { screens: 1, text: true, video: false }, 0);
    let click = |tool: &mut SnapTool, at| tool.on_intent(Intent::Click { at, shift: false }, Held::default(), on);
    let drag = |tool: &mut SnapTool| {
        let (from, to) = (point(15, 15), point(45, 35));
        tool.on_intent(Intent::DragStarted { from, to }, Held::default(), on);
        tool.on_intent(Intent::DragEnded { from, to }, Held::default(), on)
    };
    for key in POINTER_KEYS.iter().filter(|key| key.scope == ToolScope::Snap) {
        let done = match key.id {
            "snap.click_window" => click(&mut photo(SnapMode::Region), point(80, 50)) == SnapAction::HoldArea(windows[0].frame()),
            "snap.click_control" => {
                let mut tool = photo(SnapMode::Region);
                tool.on_intent(Intent::Aim { at: point(30, 30) }, Held::default(), on);
                matches!(click(&mut tool, point(30, 30)), SnapAction::HoldArea(area) if area.left == 20)
            }
            "snap.click_whole_window" => click(&mut photo(SnapMode::Window), point(30, 30)) == SnapAction::Capture(Some(windows[0].frame())),
            "snap.click_screen" => matches!(click(&mut photo(SnapMode::Screen), point(30, 30)), SnapAction::Capture(Some(_))),
            "snap.click_all_screens" => {
                let offer = SnapOffer { screens: 2, text: true, video: false };
                let mut two = SnapTool::new(SnapKind::Photo, SnapMode::AllScreens, offer, 0);
                click(&mut two, point(30, 30)) == SnapAction::Capture(None)
            }
            "snap.drag" => matches!(drag(&mut photo(SnapMode::Region)), SnapAction::HoldArea(_)),
            "snap.drag_text" => matches!(drag(&mut photo(SnapMode::Text)), SnapAction::HoldArea(_)),
            "snap.wheel" => {
                let mut tool = photo(SnapMode::Region);
                tool.on_intent(Intent::Aim { at: point(30, 30) }, Held::default(), on);
                let innermost = tool.stage() == SnapStage::AimElement;
                let away = tool.step(wheel_steps_in(120), on) && tool.stage() == SnapStage::AimWindow;
                let toward = tool.step(wheel_steps_in(-120), on) && tool.stage() == SnapStage::AimElement;
                innermost && away && toward && !tool.step(wheel_steps_in(-120), on)
            }
            other => panic!("{other} has no check: add what it promises"),
        };
        assert!(done, "{} does not do what its hint says", key.id);
    }
}

#[test]
fn the_loupe_keys_and_the_wheel_reach_the_loupe_in_every_held_stage_and_the_hint_says_so() {
    let heard = |letter| key_action(KeyEvent::Character(letter), ToolKind::Snap);
    assert_eq!(heard('l'), Some(KeyAction::Capture(SnapKey::Loupe)));
    assert_eq!(heard('+'), Some(KeyAction::Capture(SnapKey::ZoomIn)));
    assert_eq!(heard('-'), Some(KeyAction::Capture(SnapKey::ZoomOut)));
    let desk = desk();
    let on = Desk { frames: &desk, windows: &[], boxes: &[] };
    let offer = SnapOffer { screens: 1, text: true, video: true };
    let loupe = TOOL_KEYS.iter().find(|def| def.id == "snap.loupe").and_then(|def| def.hint).expect("the loupe key is hinted");
    for (kind, mode) in [(SnapKind::Photo, SnapMode::Region), (SnapKind::Photo, SnapMode::Text), (SnapKind::Video, SnapMode::Region)] {
        let mut tool = SnapTool::new(kind, mode, offer, 0);
        let (from, to) = (point(10, 10), point(50, 40));
        tool.on_intent(Intent::DragStarted { from, to }, Held::default(), on);
        tool.on_intent(Intent::DragEnded { from, to }, Held::default(), on);
        assert!(tool.held(), "{kind:?} {mode:?}");
        assert!(loupe.stages.contains(&tool.stage()), "{kind:?} {mode:?}: {:?} lists the loupe", tool.stage());
    }
    assert!(OVERLAY_INPUT.contains("ActiveTool::Snap(tool) => !tool.held(),"), "a held area has no level: the wheel zooms");
    assert!(OVERLAY_INPUT.contains("Heard::Wheel(delta) if levels => self.step_snap_level(wheel_steps_in(delta))"));
}

#[test]
fn the_wheel_zooms_the_loupe_in_both_tools() {
    let wheel = POINTER_KEYS.iter().find(|key| key.pointer == Pointer::Wheel).expect("the wheel is listed");
    assert_eq!(wheel.scope, ToolScope::Both);
    assert!(OVERLAY_INPUT.contains("MouseEvent::Wheel { delta, .. } => Heard::Wheel(delta)"));
    assert!(OVERLAY_INPUT.contains("Heard::Wheel(delta) => self.step_loupe(delta > 0)"));
}
