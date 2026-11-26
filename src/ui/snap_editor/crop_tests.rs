//! The Crop tool end to end on a view and a document: the drag of a grip, the
//! inside and a fresh sweep, the clamp to the still, Enter, Esc, Apply and
//! Cancel, what the canvas shows after, and undo.

// -- Crate Imports --
use super::crop_draw::draw_crop;
use super::{EditorKey, EditorOutcome, EditorTarget, EditorView};
use crate::config::{BarStyle, EditorDone, EditorState, EditorTool};
use crate::render::theme::{InstrumentPalette, Palette};
use crate::render::{Color, DocumentView,LogicalPoint, LogicalRect, RenderDevice};
use crate::screen_tools::{Document, EditLabel, MarkKind, Pixel, StillRect, VirtualRect};

const INK: Pixel = Pixel { red: 9, green: 8, blue: 7 };

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> StillRect {
    StillRect { left, top, right, bottom }
}

/// A Crop view of a 400 x 300 still at 100 percent, its middle (200, 150) under (526.5, 346.5).
fn cropping() -> EditorView {
    let mut view = EditorView::restored(&EditorState::default(), (400, 300), 96, true);
    view.zoom.set_canvas(LogicalRect { left: 53.0, top: 85.0, right: 1000.0, bottom: 608.0 });
    view.arm(EditorTool::Crop);
    view
}

/// The window's point over the still point (`x`, `y`).
fn over(x: f32, y: f32) -> LogicalPoint {
    LogicalPoint { x: 526.5 + x - 200.0, y: 346.5 + y - 150.0 }
}

/// A drag with the left button from the still point `from` to `to`.
fn drag(view: &mut EditorView, from: (f32, f32), to: (f32, f32), shift: bool) {
    assert!(view.begin_mark(over(from.0, from.1)), "the press {from:?} begins a drag");
    view.drag_mark(over(to.0, to.1), shift);
    assert!(view.end_mark(over(to.0, to.1), shift).is_none(), "a crop drag makes no mark");
}

fn document() -> Document {
    Document::new(400, 300).expect("a document")
}

#[test]
fn the_rectangle_starts_as_the_whole_still_and_a_grip_pulls_it_in() {
    let mut view = cropping();
    assert_eq!((view.crop_rect(), view.crop_size()), (rect(0.0, 0.0, 400.0, 300.0), (400, 300)));
    assert!(view.begin_mark(over(400.0, 300.0)) && view.holds_mark());
    view.drag_mark(over(300.0, 200.0), false);
    assert_eq!((view.crop_rect(), view.crop_size()), (rect(0.0, 0.0, 300.0, 200.0), (300, 200)), "the readout follows the drag");
    view.end_mark(over(300.0, 200.0), false);
    assert!(!view.holds_mark());
    assert_eq!(view.crop_rect(), rect(0.0, 0.0, 300.0, 200.0), "the edit is kept");
}

#[test]
fn a_grip_held_by_its_edge_keeps_the_offset_the_press_found_and_never_leaves_the_still() {
    let mut view = cropping();
    drag(&mut view, (400.0, 150.0), (300.0, 150.0), false);
    assert_eq!(view.crop_rect(), rect(0.0, 0.0, 300.0, 300.0), "the right edge alone");
    drag(&mut view, (0.0, 0.0), (-80.0, -80.0), false);
    assert_eq!(view.crop_rect(), rect(0.0, 0.0, 300.0, 300.0), "past the still's corner: held on it");
    drag(&mut view, (0.0, 150.0), (4000.0, 150.0), false);
    assert_eq!(view.crop_rect().left, 296.0, "the left edge stops 4 pixels short of the right one");
}

#[test]
fn the_inside_moves_the_rectangle_and_the_still_s_edge_stops_it() {
    let mut view = cropping();
    drag(&mut view, (400.0, 300.0), (300.0, 200.0), false);
    drag(&mut view, (150.0, 100.0), (200.0, 160.0), false);
    assert_eq!(view.crop_rect(), rect(50.0, 60.0, 350.0, 260.0));
    drag(&mut view, (200.0, 160.0), (900.0, 900.0), false);
    assert_eq!(view.crop_rect(), rect(100.0, 100.0, 400.0, 300.0), "pushed against the right and bottom edges, its size kept");
}

#[test]
fn a_press_outside_the_rectangle_sweeps_a_new_one_and_a_click_changes_nothing() {
    let mut view = cropping();
    drag(&mut view, (400.0, 300.0), (300.0, 200.0), false);
    drag(&mut view, (350.0, 250.0), (390.0, 290.0), false);
    assert_eq!(view.crop_rect(), rect(350.0, 250.0, 390.0, 290.0));
    drag(&mut view, (100.0, 100.0), (110.0, 100.0), false);
    assert_eq!(view.crop_rect(), rect(350.0, 250.0, 390.0, 290.0), "a press outside it that went 10 across and nowhere down is no rectangle");
    drag(&mut view, (370.0, 270.0), (370.0, 270.0), false);
    assert_eq!(view.crop_rect(), rect(350.0, 250.0, 390.0, 290.0), "a click on the inside moves nothing");
}

#[test]
fn shift_keeps_the_rectangle_s_proportions_and_the_rectangle_stays_on_the_still() {
    let mut view = cropping();
    drag(&mut view, (400.0, 300.0), (300.0, 200.0), false);
    drag(&mut view, (300.0, 200.0), (150.0, 150.0), true);
    assert_eq!(view.crop_rect(), rect(0.0, 0.0, 225.0, 150.0), "3 to 2 kept");
    assert!(view.begin_mark(over(225.0, 150.0)));
    view.drag_mark(over(399.0, 100.0), true);
    let held = view.crop_rect();
    assert!(held.right <= 400.0 && held.bottom <= 300.0 && (held.width() / held.height() - 1.5).abs() < 0.01, "{held:?}");
}

#[test]
fn enter_applies_the_rectangle_as_one_undo_step_and_the_marks_outside_it_stay() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let mut view = cropping();
    let mut document = document();
    document.add(MarkKind::Rectangle { bounds: rect(330.0, 220.0, 390.0, 280.0) }, INK, 4.0).expect("a rectangle outside the crop");
    drag(&mut view, (400.0, 300.0), (300.0, 200.0), false);
    assert!(view.press_key(&mut document, &measure, EditorKey::Enter));
    assert_eq!(document.crop(), Some(VirtualRect { left: 0, top: 0, right: 300, bottom: 200 }));
    assert_eq!((document.undo_label(), view.tool), (Some(EditLabel::Cropped), EditorTool::Select));
    assert_eq!(document.marks().len(), 1, "the mark outside the crop is kept, not deleted");
    assert_eq!(view.output_size(), (300, 200), "the status bar names the output");
    assert!(document.undo());
    view.follow(&document);
    assert_eq!((document.crop(), document.marks().len(), view.output_size()), (None, 1, (400, 300)), "one undo restores the crop and keeps the marks");
    assert!(document.redo());
    view.follow(&document);
    assert_eq!(view.output_size(), (300, 200));
}

#[test]
fn apply_and_cancel_come_from_the_strip_and_cancel_leaves_the_document_alone() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let mut view = cropping();
    let mut document = document();
    drag(&mut view, (400.0, 300.0), (300.0, 200.0), false);
    view.press(Some(EditorTarget::Cancel));
    let outcome = view.release(Some(EditorTarget::Cancel));
    assert_eq!(outcome, EditorOutcome::Cancel);
    assert!(!view.act(&mut document, &measure, outcome), "no document change");
    assert_eq!((document.crop(), document.can_undo(), view.tool, view.crop_rect()), (None, false, EditorTool::Select, rect(0.0, 0.0, 400.0, 300.0)));
    view.arm(EditorTool::Crop);
    drag(&mut view, (400.0, 300.0), (200.0, 100.0), false);
    view.press(Some(EditorTarget::Apply));
    let outcome = view.release(Some(EditorTarget::Apply));
    assert_eq!(outcome, EditorOutcome::Apply);
    assert!(view.act(&mut document, &measure, outcome));
    assert_eq!(document.crop(), Some(VirtualRect { left: 0, top: 0, right: 200, bottom: 100 }));
}

#[test]
fn escape_ends_a_drag_first_then_leaves_crop_without_applying_and_then_belongs_to_the_window() {
    let mut view = cropping();
    let document = document();
    drag(&mut view, (400.0, 300.0), (300.0, 200.0), false);
    assert!(view.begin_mark(over(300.0, 200.0)));
    view.drag_mark(over(100.0, 100.0), false);
    assert!(view.escape() && !view.holds_mark(), "the drag first");
    assert_eq!((view.tool, view.crop_rect()), (EditorTool::Crop, rect(0.0, 0.0, 300.0, 200.0)), "the earlier edit stands");
    assert!(view.escape());
    assert_eq!((view.tool, view.crop_rect()), (EditorTool::Select, rect(0.0, 0.0, 400.0, 300.0)));
    assert!(document.crop().is_none() && !view.escape(), "then the window's own close");
}

#[test]
fn a_rectangle_over_the_whole_still_clears_the_crop_and_one_that_changed_nothing_adds_no_step() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let mut view = cropping();
    let mut document = document();
    view.press_key(&mut document, &measure, EditorKey::Enter);
    assert_eq!(view.tool, EditorTool::Select, "Enter applies and leaves Crop");
    assert!(!document.can_undo(), "the whole still, applied: no crop and no step");
    view.arm(EditorTool::Crop);
    drag(&mut view, (400.0, 300.0), (100.0, 100.0), false);
    view.press_key(&mut document, &measure, EditorKey::Enter);
    view.arm(EditorTool::Crop);
    assert_eq!(view.crop_rect(), rect(0.0, 0.0, 100.0, 100.0), "re-entering Crop edits the existing crop");
    drag(&mut view, (100.0, 100.0), (400.0, 300.0), false);
    view.press_key(&mut document, &measure, EditorKey::Enter);
    assert_eq!((document.crop(), view.output_size()), (None, (400, 300)), "dragged back out to the whole still");
    assert_eq!(document.undo_label(), Some(EditLabel::Cropped));
}

#[test]
fn the_canvas_shows_the_cropped_part_after_apply_and_the_whole_still_again_while_cropping() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let mut view = cropping();
    let mut document = document();
    assert_eq!(view.shown_area(), ((0, 0), (400, 300)));
    drag(&mut view, (0.0, 0.0), (100.0, 100.0), false);
    drag(&mut view, (400.0, 300.0), (300.0, 250.0), false);
    view.press_key(&mut document, &measure, EditorKey::Enter);
    assert_eq!(view.shown_area(), ((100, 100), (200, 150)));
    view.show_area();
    let shown = view.zoom.still_rect();
    assert_eq!((shown.width(), shown.height()), (200.0, 150.0), "at 100 percent the cropped part is 200 by 150 DIPs");
    let corner = view.still_point(LogicalPoint { x: 5000.0, y: 5000.0 });
    assert_eq!((corner.x, corner.y), (300.0, 250.0), "a pointer past it stops at the crop's edge");
    view.arm(EditorTool::Crop);
    assert_eq!(view.shown_area(), ((0, 0), (400, 300)), "re-entering Crop shows the whole still to edit the crop in");
}

fn crop_of(right: i32, bottom: i32) -> Option<VirtualRect> {
    Some(VirtualRect { left: 0, top: 0, right, bottom })
}

#[test]
fn switching_tool_mid_crop_applies_the_edit_whether_by_click_or_by_letter() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    for by_letter in [false, true] {
        let (mut view, mut document) = (cropping(), document());
        drag(&mut view, (400.0, 300.0), (300.0, 200.0), false);
        if by_letter {
            assert!(view.press_key(&mut document, &measure, EditorKey::Letter('p')));
        } else {
            view.press(Some(EditorTarget::Tool(EditorTool::Pen)));
            let outcome = view.release(Some(EditorTarget::Tool(EditorTool::Pen)));
            assert_eq!(outcome, EditorOutcome::Apply);
            assert!(view.act(&mut document, &measure, outcome));
        }
        assert_eq!((document.crop(), view.tool, document.undo_label()), (crop_of(300, 200), EditorTool::Pen, Some(EditLabel::Cropped)), "by letter: {by_letter}");
    }
}

#[test]
fn copy_save_as_and_done_apply_a_crop_being_edited_before_they_leave_the_view() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    for outcome in [EditorOutcome::Copy, EditorOutcome::SaveAs, EditorOutcome::Done(EditorDone::Replace)] {
        let (mut view, mut document) = (cropping(), document());
        drag(&mut view, (400.0, 300.0), (300.0, 200.0), false);
        view.act(&mut document, &measure, outcome);
        assert_eq!(document.crop(), crop_of(300, 200), "{outcome:?}");
    }
}

#[test]
fn select_all_after_a_crop_skips_the_marks_outside_it_and_a_crop_drops_them_from_the_selection() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = (cropping(), document());
    let inside = document.add(MarkKind::Rectangle { bounds: rect(10.0, 10.0, 60.0, 60.0) }, INK, 4.0).expect("inside");
    let outside = document.add(MarkKind::Rectangle { bounds: rect(340.0, 240.0, 390.0, 290.0) }, INK, 4.0).expect("outside");
    view.select_only(outside);
    drag(&mut view, (400.0, 300.0), (300.0, 200.0), false);
    view.press_key(&mut document, &measure, EditorKey::Enter);
    assert!(view.selection().is_empty(), "the mark that left the view is not selected");
    assert!(view.press_key(&mut document, &measure, EditorKey::SelectAll));
    assert_eq!(view.selection(), [inside]);
}

#[test]
fn the_zoom_is_kept_across_entering_and_leaving_crop_and_refits_only_when_the_crop_changes() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = (cropping(), document());
    drag(&mut view, (400.0, 300.0), (300.0, 200.0), false);
    view.press_key(&mut document, &measure, EditorKey::Enter);
    view.show_area();
    view.zoom.zoom_to(2.0, None);
    view.arm(EditorTool::Crop);
    view.show_area();
    assert_eq!((view.zoom.percent(), view.zoom.shown().1), (200, (400, 300)), "the whole still, at the same zoom");
    assert!(view.escape());
    view.show_area();
    assert_eq!((view.zoom.percent(), view.zoom.shown().1), (200, (300, 200)), "back on the crop, at the same zoom");
    assert!(view.press_key(&mut document, &measure, EditorKey::Undo));
    view.show_area();
    assert!(view.zoom.is_fit() && view.zoom.shown().1 == (400, 300), "a changed crop refits");
}

#[test]
fn the_crop_chrome_dims_what_lies_outside_the_rectangle_and_leaves_the_inside_clear() {
    let device = RenderDevice::new().expect("a render device");
    let side = 200.0;
    let still = LogicalRect { left: 0.0, top: 0.0, right: side, bottom: side };
    let drawn = device.draw_pixels(200, 96, |context| {
        draw_crop(context, (&InstrumentPalette::new(Palette::CORRIDOR), BarStyle::Premium), (DocumentView::IDENTITY, still, still), (rect(60.0, 70.0, 160.0, 170.0), (100, 100)))
    });
    let drawn = drawn.expect("drawn");
    let alpha = |x: usize, y: usize| drawn.bytes()[(y * 200 + x) * 4 + 3];
    assert!(alpha(10, 190) > 0, "outside: dimmed");
    assert_eq!(alpha(110, 120), 0, "inside: clear");
    assert!(alpha(110, 70) > 0 || alpha(110, 69) > 0, "the frame lies on the rectangle's edge");
}

#[test]
fn the_crop_dims_the_still_dark_with_the_instrument_palette_whatever_the_window_s_ground() {
    let device = RenderDevice::new().expect("a render device");
    let side = 200.0;
    let still = LogicalRect { left: 0.0, top: 0.0, right: side, bottom: side };
    // The window is light; the editor hands the crop the instrument palette, not its own.
    let (live, instrument) = (Palette::CORRIDOR_LIGHT, InstrumentPalette::new(Palette::CORRIDOR));
    let drawn = device
        .draw_pixels(200, 96, |context| {
            context.fill_rect(still, Color::from_rgb8(255, 255, 255))?;
            draw_crop(context, (&instrument, BarStyle::Premium), (DocumentView::IDENTITY, still, still), (rect(60.0, 70.0, 160.0, 170.0), (100, 100)))
        })
        .expect("drawn");
    let outside = &drawn.bytes()[(190 * 200 + 10) * 4..][..4];
    let inside = &drawn.bytes()[(120 * 200 + 110) * 4..][..4];
    assert!(outside[..3].iter().all(|channel| *channel < 140), "dark, not milk: {outside:?}");
    assert_eq!(inside, &[255, 255, 255, 255][..],"the crop's inside stays clear");
    assert!(live.surface_base.red > 0.8,"the light live base would have turned the dim to milk");
}
