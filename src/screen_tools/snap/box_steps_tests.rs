//! Smart selection's steps driven as the session drives them: the innermost
//! box lit first, steps out and back without wrapping, a step holding inside
//! what it lit and letting go outside it, and where a lit element's plate
//! stands.

// -- Crate Imports --
use super::box_index::BoxIndex;
use super::capture_kinds::{Desk, Held, SnapAction, SnapKind, SnapMode, SnapOffer, SnapStage};
use super::selection::Taken;
use super::smart_area::ElementKind;
use super::snap_tool::SnapTool;
use super::window_hits::HitWindow;
use crate::screen_tools::session::frame_set::{FrameSet, Pixel, VirtualRect};
use crate::screen_tools::session::session_state::Intent;
use crate::screen_tools::test_support::{GREY, ORANGE, TEAL, painted, point};

fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
    VirtualRect { left, top, right, bottom }
}

/// A grey screen with a teal window from 100 to 500 across and 100 to 400
/// down and an orange swatch in it from 150 to 250 and 150 to 230.
fn screen() -> FrameSet<Vec<u8>> {
    let shapes = [(area(100, 100, 500, 400), TEAL), (area(150, 150, 250, 230), ORANGE)];
    FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &shapes)])
}

fn windows() -> Vec<HitWindow> {
    vec![HitWindow::new(7, area(100, 100, 500, 400), &[], true), HitWindow::new(8, area(520, 20, 580, 90), &[], true)]
}

fn boxes_of(frames: &FrameSet<Vec<u8>>) -> Vec<BoxIndex> {
    frames.frames().iter().map(BoxIndex::new).collect()
}

fn photo() -> SnapTool {
    SnapTool::new(SnapKind::Photo, SnapMode::Region, SnapOffer { screens: 1, text: true, video: false }, 0)
}

fn lit(tool: &SnapTool) -> Option<VirtualRect> {
    tool.shown().map(|shown| shown.area)
}

const FREE: Held = Held { control: false, space: false };

#[test]
fn the_hover_lights_the_innermost_box_and_steps_out_and_back_without_wrapping() {
    let (frames, windows) = (screen(), windows());
    let boxes = boxes_of(&frames);
    let desk = Desk { frames: &frames, windows: &windows, boxes: &boxes };
    let mut tool = photo();
    tool.on_intent(Intent::Aim { at: point(200, 200) }, FREE, desk);
    let element = tool.shown().expect("lit");
    assert_eq!((element.area, element.taken), (area(150, 150, 250, 230), Taken::Element(ElementKind::VisualBox)));
    assert_eq!(element.trace, Some(area(100, 100, 500, 400)), "the window is traced round it");
    assert_eq!(tool.stage(), SnapStage::AimElement);
    assert!(!tool.step(true, desk), "nothing past the innermost");
    assert!(tool.step(false, desk), "the wheel away steps out");
    assert_eq!((tool.stage(), tool.shown().map(|shown| shown.taken)), (SnapStage::AimWindow, Some(Taken::Window(0))));
    assert!(!tool.step(false, desk), "nothing past the window");
    tool.on_intent(Intent::Aim { at: point(210, 210) }, FREE, desk);
    assert_eq!(tool.stage(), SnapStage::AimWindow, "the step holds inside what it lit");
    let click = tool.on_intent(Intent::Click { at: point(210, 210), shift: false }, FREE, desk);
    assert_eq!(click, SnapAction::HoldArea(area(100, 100, 500, 400)), "a click holds the step");
    assert!(tool.cancel(desk), "Esc lets it go");
    tool.on_intent(Intent::Aim { at: point(550, 50) }, FREE, desk);
    assert_eq!((tool.stage(), tool.shown().map(|shown| shown.taken)), (SnapStage::AimQuiet, Some(Taken::Window(1))));
    assert!(!tool.step(true, desk) && !tool.step(false, desk), "the quiet case: no step either way");
    tool.on_intent(Intent::Aim { at: point(200, 200) }, FREE, desk);
    assert_eq!(tool.stage(), SnapStage::AimElement, "another window starts at the innermost again");
}

#[test]
fn a_step_out_resets_to_the_innermost_once_the_pointer_leaves_what_it_lit() {
    let frames = screen();
    let windows = [HitWindow::new(7, area(100, 100, 500, 400), &[area(120, 120, 300, 300)], true)];
    let boxes = boxes_of(&frames);
    let desk = Desk { frames: &frames, windows: &windows, boxes: &boxes };
    let mut tool = photo();
    tool.on_intent(Intent::Aim { at: point(200, 200) }, FREE, desk);
    assert_eq!(lit(&tool), Some(area(150, 150, 250, 230)), "the swatch, innermost");
    assert!(tool.step(false, desk));
    assert_eq!(lit(&tool), Some(area(120, 120, 300, 300)), "the child window holding it");
    tool.on_intent(Intent::Aim { at: point(290, 290) }, FREE, desk);
    assert_eq!(lit(&tool), Some(area(120, 120, 300, 300)), "still inside the child: the step holds");
    tool.on_intent(Intent::Aim { at: point(350, 350) }, FREE, desk);
    assert_eq!(lit(&tool), Some(area(100, 100, 500, 400)), "outside it: the innermost there, the window");
    tool.on_intent(Intent::Aim { at: point(200, 200) }, FREE, desk);
    assert_eq!(lit(&tool), Some(area(150, 150, 250, 230)), "back over the swatch: the innermost, not the child");
    assert!(tool.step(false, desk) && tool.step(true, desk), "out and back in");
    assert_eq!(lit(&tool), Some(area(150, 150, 250, 230)));
    tool.on_intent(Intent::Aim { at: point(290, 290) }, FREE, desk);
    assert_eq!(lit(&tool), Some(area(120, 120, 300, 300)), "stepped back in, the hover follows the pointer");
}

#[test]
fn a_step_out_holds_inside_what_it_lit_where_that_point_s_own_steps_pass_it_by() {
    // A 400 x 300 panel holding a 380 x 260 text area and an 80 x 30 button.
    let (panel, text_area, button) = (area(100, 100, 500, 400), area(110, 102, 490, 362), area(410, 368, 490, 398));
    let shapes = [(panel, Pixel { red: 90, green: 90, blue: 90 }), (text_area, ORANGE), (button, TEAL)];
    let frames = FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &shapes)]);
    let boxes = boxes_of(&frames);
    let desk = Desk { frames: &frames, windows: &[], boxes: &boxes };
    let mut tool = photo();
    tool.on_intent(Intent::Aim { at: point(450, 383) }, FREE, desk);
    assert_eq!(lit(&tool), Some(button), "the button, innermost");
    // The text area's and the button's edges make boxes of their own on the
    // way out; the panel is reached a step or two later.
    while lit(&tool) != Some(panel) && tool.step(false, desk) {}
    assert_eq!(lit(&tool), Some(panel), "stepped out to the panel");
    // Over the text area the panel is under 1.5 times its area: no step lights it there.
    tool.on_intent(Intent::Aim { at: point(300, 200) }, FREE, desk);
    assert_eq!(lit(&tool), Some(panel), "still inside the panel: it stays lit");
    assert_eq!(tool.stage(), SnapStage::AimElement);
    assert!(tool.step(true, desk));
    let inner = lit(&tool).expect("lit");
    assert!(inner != panel && panel.left <= inner.left && inner.right <= panel.right, "in from the panel: {inner:?}");
    assert!(inner.contains(point(300, 200)), "what holds the pointer");
}

#[test]
fn a_lit_window_keeps_its_plate_over_it_whatever_is_above() {
    let frames = FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &[(area(110, 80, 160, 92), ORANGE)])]);
    let windows = windows();
    let mut tool = photo();
    tool.on_intent(Intent::Aim { at: point(300, 300) }, FREE, Desk { frames: &frames, windows: &windows, boxes: &[] });
    assert_eq!(tool.shown().map(|shown| (shown.taken, shown.label_above)), Some((Taken::Window(0), false)));
}

#[test]
fn a_box_with_its_label_above_puts_its_plate_under_it() {
    let field = (area(100, 200, 400, 236), TEAL);
    let plate = |shapes: &[(VirtualRect, Pixel)]| {
        let frames = FrameSet::new(vec![painted((0, 0), (600, 400), 96, GREY, shapes)]);
        let boxes = boxes_of(&frames);
        let mut tool = photo();
        tool.on_intent(Intent::Aim { at: point(250, 218) }, FREE, Desk { frames: &frames, windows: &[], boxes: &boxes });
        tool.shown().map(|shown| (shown.area, shown.label_above))
    };
    assert_eq!(plate(&[(area(104, 180, 160, 192), ORANGE), field]), Some((field.0, true)), "a label over the field");
    assert_eq!(plate(&[field]), Some((field.0, false)));
}
