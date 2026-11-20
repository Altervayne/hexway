//! The Crop tool beside the rest of the view: a readout below 100 percent,
//! the undo with Crop armed, a selected mark and an open text box.

// -- Crate Imports --
use super::{BoxKey, EditorKey, EditorTarget, EditorView};
use crate::config::{EditorState, EditorTool};
use crate::render::{LogicalPoint, LogicalRect, RenderDevice};
use crate::screen_tools::{Document, MarkKind, Pixel, StillRect, VirtualRect};

const INK: Pixel = Pixel { red: 9, green: 8, blue: 7 };

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> StillRect {
    StillRect { left, top, right, bottom }
}

fn crop_of(right: i32, bottom: i32) -> Option<VirtualRect> {
    Some(VirtualRect { left: 0, top: 0, right, bottom })
}

/// A Crop view of a 400 x 300 still at 100 percent, its middle (200, 150) under (526.5, 346.5).
fn cropping() -> (EditorView, Document) {
    let mut view = EditorView::restored(&EditorState::default(), (400, 300), 96, true);
    view.zoom.set_canvas(LogicalRect { left: 53.0, top: 85.0, right: 1000.0, bottom: 608.0 });
    view.arm(EditorTool::Crop);
    (view, Document::new(400, 300).expect("a document"))
}

fn over(x: f32, y: f32) -> LogicalPoint {
    LogicalPoint { x: 526.5 + x - 200.0, y: 346.5 + y - 150.0 }
}

fn drag(view: &mut EditorView, from: (f32, f32), to: (f32, f32)) {
    assert!(view.begin_mark(over(from.0, from.1)));
    view.drag_mark(over(to.0, to.1), false);
    view.end_mark(over(to.0, to.1), false);
}

#[test]
fn below_100_percent_the_readout_is_the_size_that_is_applied() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = cropping();
    view.zoom.set_canvas(LogicalRect { left: 53.0, top: 85.0, right: 453.0, bottom: 285.0 });
    assert!(view.zoom.percent() < 100);
    let (placed, k) = (view.zoom.placement(), view.zoom.per_pixel());
    let on = |x: f32, y: f32| LogicalPoint { x: placed.origin.x + x * k, y: placed.origin.y + y * k };
    assert!(view.begin_mark(on(400.0, 300.0)));
    view.drag_mark(on(237.3, 151.9), false);
    let shown = view.crop_size();
    view.end_mark(on(237.3, 151.9), false);
    view.press_key(&mut document, &measure, EditorKey::Enter);
    let area = document.crop().expect("a crop");
    assert_eq!(((area.right - area.left) as u32, (area.bottom - area.top) as u32), shown);
    assert_eq!(view.output_size(), shown);
}

#[test]
fn undo_and_redo_with_crop_armed_walk_the_crop_and_drop_an_edit_the_document_moved_away_from() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = cropping();
    drag(&mut view, (400.0, 300.0), (300.0, 200.0));
    view.press_key(&mut document, &measure, EditorKey::Enter);
    view.arm(EditorTool::Crop);
    drag(&mut view, (300.0, 200.0), (100.0, 100.0));
    assert_eq!(view.crop_rect(), rect(0.0, 0.0, 100.0, 100.0));
    assert!(view.press_key(&mut document, &measure, EditorKey::Undo));
    assert_eq!((document.crop(), view.crop_rect(), view.tool), (None, rect(0.0, 0.0, 400.0, 300.0), EditorTool::Crop), "the edit went with the crop it was made on");
    assert!(view.press_key(&mut document, &measure, EditorKey::Redo));
    assert_eq!((document.crop(), view.crop_rect()), (crop_of(300, 200), rect(0.0, 0.0, 300.0, 200.0)));
}

#[test]
fn a_selected_mark_does_not_follow_into_crop_and_a_text_box_open_before_it_is_committed_first() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = cropping();
    view.arm(EditorTool::Select);
    let id = document.add(MarkKind::Rectangle { bounds: rect(10.0, 10.0, 60.0, 60.0) }, INK, 4.0).expect("a mark");
    view.select_only(id);
    view.arm(EditorTool::Crop);
    assert!(view.selection().is_empty(), "arming Crop drops the selection");
    view.arm(EditorTool::Text);
    assert!(view.begin_text(over(100.0, 100.0)));
    view.text_key(&mut document, &measure, BoxKey::Type('a'));
    let rail = Some(EditorTarget::Tool(EditorTool::Crop));
    assert!(!view.press_while_typing(&mut document, &measure, (rail, over(0.0, 0.0)), false));
    view.press(rail);
    view.release(rail);
    assert!(!view.is_typing() && view.tool == EditorTool::Crop);
    drag(&mut view, (400.0, 300.0), (300.0, 200.0));
    view.press_key(&mut document, &measure, EditorKey::Enter);
    assert_eq!((document.crop(), document.marks().len()), (crop_of(300, 200), 2), "the text was committed and both marks are kept");
}
