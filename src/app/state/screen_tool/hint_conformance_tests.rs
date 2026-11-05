//! A hint is never a promise the tool does not keep: every gesture the tables
//! list for a screen tool runs through the tool that answers it. The keys
//! are checked against their matcher in `key_actions`. The wheel, which has
//! no matcher, is checked in the mouse handler's text.

// -- Crate Imports --
use crate::screen_tools::{
    Frame, FrameSet, Intent, Mode, Modifiers, PickAction, PickTool, SpanAction, SpanTool, Unit, VirtualPoint,
};
use crate::shortcuts::{POINTER_KEYS, Pointer, ToolScope};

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
fn the_wheel_zooms_the_loupe_in_both_tools() {
    let wheel = POINTER_KEYS.iter().find(|key| key.pointer == Pointer::Wheel).expect("the wheel is listed");
    assert_eq!(wheel.scope, ToolScope::Both);
    assert!(OVERLAY_INPUT.contains("MouseEvent::Wheel { delta, .. } => Heard::Wheel(delta)"));
    assert!(OVERLAY_INPUT.contains("Heard::Wheel(delta) => self.step_loupe(delta > 0)"));
}
